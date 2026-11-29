//! The save tail: state that an engine other than the original keeps inside a `.sav`.
//!
//! OpenBA writes it and the Banished-Interop-Spec describes it (`docs/saves/save-tail-v2.md`).
//! The original game ignores the bytes after the last record of the game-state stream, so the
//! tail rides there ([`crate::savegame::GameState::tail`]). This module reads and writes the
//! chunk's own layout. Which records the game keeps is decided elsewhere (`unbanished_sim::save_tail`).
//!
//! Layout (little-endian): magic `0x53545845`, version, record count, the records, then the body
//! length and the CRC-32 of the body, so the last 8 bytes are fixed. A version 2 record is
//! `kind`, `flags`, an id length and the id, a format version, a payload length and the payload.

use crate::crc::crc32;
use crate::error::{format_err, Result};

/// The chunk's first four bytes, `EXTS`.
pub const MAGIC: u32 = 0x5354_5845;
/// The newest chunk version this module reads and the only one it writes.
pub const VERSION: u32 = 2;
/// A record of a rule set the town was played under (the town's lock set).
pub const KIND_EXTENSION: u8 = 1;
/// A record of presentation state: never part of the lock set, never fatal.
pub const KIND_HOST: u8 = 2;
/// A reader that does not know the record's kind must refuse the save.
pub const FLAG_MUST_UNDERSTAND: u8 = 1;

const MAX_ID: usize = 64;
const MIN_LEN: usize = 20;

/// One record of the tail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// [`KIND_EXTENSION`] or [`KIND_HOST`].
    pub kind: u8,
    /// Bit 0 is [`FLAG_MUST_UNDERSTAND`].
    pub flags: u8,
    /// The extension's or host's id: `[a-z0-9_]`, 1 to 64 bytes.
    pub id: String,
    /// The version of the payload's own layout, at least 1.
    pub format_version: i32,
    /// The payload, which only the extension or host can read.
    pub payload: Vec<u8>,
}

/// A parsed tail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tail {
    /// The chunk's version, 1 or 2.
    pub version: u32,
    /// The records of the two known kinds, in the order written.
    pub records: Vec<Record>,
}

/// Does `id` have the form an id must have?
pub fn valid_id(id: &str) -> bool {
    (1..=MAX_ID).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.data.len());
        let Some(end) = end else {
            return format_err("save tail: a record runs past the end");
        };
        let s = &self.data[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
}

/// Read the bytes after the last record of a game-state stream.
///
/// `Ok(None)` for no bytes, or bytes that do not start with the magic (not a tail: ignored).
/// An error for a tail that is cut short, fails its checksum, has a newer version, has a record
/// that does not parse, repeats an extension id, or has a record of an unknown kind that must be
/// understood. A record of an unknown kind that need not be understood is left out.
pub fn parse(bytes: &[u8]) -> Result<Option<Tail>> {
    if bytes.len() < 4 || bytes[..4] != MAGIC.to_le_bytes() {
        return Ok(None);
    }
    if bytes.len() < MIN_LEN {
        return format_err("save tail: shorter than its header and trailer");
    }
    let n = bytes.len();
    let body_len = u32::from_le_bytes(bytes[n - 8..n - 4].try_into().unwrap()) as usize;
    if body_len != n - 8 {
        return format_err("save tail: the body length does not match the size");
    }
    let want = u32::from_le_bytes(bytes[n - 4..].try_into().unwrap());
    let body = &bytes[..n - 8];
    if crc32(body.iter().copied()) != want {
        return format_err("save tail: bad checksum");
    }
    let mut c = Cursor { data: body, pos: 4 };
    let version = c.u32()?;
    if version != 1 && version != 2 {
        return format_err(format!(
            "save tail: version {version} is newer than this game reads"
        ));
    }
    let count = c.u32()?;
    let mut records: Vec<Record> = Vec::new();
    for _ in 0..count {
        let (kind, flags) = if version == 1 {
            (KIND_EXTENSION, FLAG_MUST_UNDERSTAND)
        } else {
            (c.u8()?, c.u8()?)
        };
        let id_len = c.u32()? as usize;
        if !(1..=MAX_ID).contains(&id_len) {
            return format_err("save tail: an id is empty or longer than 64 bytes");
        }
        let id = std::str::from_utf8(c.take(id_len)?)
            .ok()
            .filter(|s| valid_id(s))
            .map(str::to_string);
        let Some(id) = id else {
            return format_err("save tail: an id has characters outside a-z, 0-9 and _");
        };
        let format_version = c.u32()? as i32;
        if format_version < 1 {
            return format_err("save tail: a record's format version is below 1");
        }
        let payload_len = c.u32()? as usize;
        let payload = c.take(payload_len)?.to_vec();
        match kind {
            KIND_EXTENSION | KIND_HOST => {
                if kind == KIND_EXTENSION && records.iter().any(|r| r.kind == kind && r.id == id) {
                    return format_err(format!("save tail: extension {id} appears twice"));
                }
                records.push(Record {
                    kind,
                    flags,
                    id,
                    format_version,
                    payload,
                });
            }
            _ if flags & FLAG_MUST_UNDERSTAND != 0 => {
                return format_err(format!("save tail: record kind {kind} must be understood"));
            }
            _ => {} // a kind from a later version that need not be understood: left out
        }
    }
    if c.pos != body.len() {
        return format_err("save tail: bytes left over after the last record");
    }
    Ok(Some(Tail { version, records }))
}

/// Write a version 2 tail. Nothing is written (an empty result) when no record is an extension
/// record: host records only travel beside one, so a town with nothing to record is saved exactly
/// as the original saves it.
pub fn encode(records: &[Record]) -> Vec<u8> {
    if !records.iter().any(|r| r.kind == KIND_EXTENSION) {
        return Vec::new();
    }
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC.to_le_bytes());
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(records.len() as u32).to_le_bytes());
    for r in records {
        out.push(r.kind);
        out.push(r.flags);
        out.extend_from_slice(&(r.id.len() as u32).to_le_bytes());
        out.extend_from_slice(r.id.as_bytes());
        out.extend_from_slice(&(r.format_version as u32).to_le_bytes());
        out.extend_from_slice(&(r.payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&r.payload);
    }
    let body_len = out.len() as u32;
    let crc = crc32(out.iter().copied());
    out.extend_from_slice(&body_len.to_le_bytes());
    out.extend_from_slice(&crc.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(kind: u8, id: &str, payload: &[u8]) -> Record {
        Record {
            kind,
            flags: if kind == KIND_EXTENSION {
                FLAG_MUST_UNDERSTAND
            } else {
                0
            },
            id: id.to_string(),
            format_version: 1,
            payload: payload.to_vec(),
        }
    }

    #[test]
    fn the_crc_matches_the_specs_check_value() {
        assert_eq!(crc32(b"123456789".iter().copied()), 0xCBF4_3926);
    }

    #[test]
    fn a_tail_reads_back_what_was_written() {
        let records = vec![
            record(KIND_EXTENSION, "restricted_foods", &[1, 2, 3]),
            record(KIND_EXTENSION, "item_priority", &[]),
            record(KIND_HOST, "toolbar", &[1, 0, 0, 0, 0]),
        ];
        let bytes = encode(&records);
        assert_eq!(&bytes[..4], b"EXTS");
        let tail = parse(&bytes).unwrap().unwrap();
        assert_eq!(tail.version, 2);
        assert_eq!(tail.records, records);
        // and writing what was read gives the same bytes
        assert_eq!(encode(&tail.records), bytes);
    }

    #[test]
    fn nothing_is_written_without_an_extension_record() {
        assert!(encode(&[]).is_empty());
        assert!(encode(&[record(KIND_HOST, "toolbar", &[0])]).is_empty());
    }

    #[test]
    fn no_bytes_or_other_bytes_are_not_a_tail() {
        assert_eq!(parse(&[]), Ok(None));
        assert_eq!(parse(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]), Ok(None));
    }

    #[test]
    fn a_damaged_tail_is_refused() {
        let bytes = encode(&[record(KIND_EXTENSION, "restricted_foods", &[9, 9])]);
        let mut cut = bytes.clone();
        cut.truncate(bytes.len() - 1);
        assert!(parse(&cut).is_err(), "cut short");
        let mut flipped = bytes.clone();
        flipped[14] ^= 1;
        assert!(parse(&flipped).is_err(), "bad checksum");
        assert!(parse(&bytes[..10]).is_err(), "only a header");
    }

    #[test]
    fn a_repeated_extension_id_is_refused() {
        let bytes = encode(&[
            record(KIND_EXTENSION, "family_tree", &[1]),
            record(KIND_EXTENSION, "family_tree", &[2]),
        ]);
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn an_unknown_kind_is_left_out_unless_it_must_be_understood() {
        let mut droppable = record(7, "later", &[1]);
        droppable.flags = 0;
        let bytes = encode(&[record(KIND_EXTENSION, "family_tree", &[]), droppable]);
        let tail = parse(&bytes).unwrap().unwrap();
        assert_eq!(tail.records.len(), 1);
        let mut needed = record(7, "later", &[1]);
        needed.flags = FLAG_MUST_UNDERSTAND;
        let bytes = encode(&[record(KIND_EXTENSION, "family_tree", &[]), needed]);
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn ids_have_a_form() {
        assert!(valid_id("walk_on_ice"));
        assert!(!valid_id(""));
        assert!(!valid_id("Walk"));
        assert!(!valid_id(&"a".repeat(65)));
    }
}
