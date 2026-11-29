//! What the game does with another engine's save tail (docs/develop/OPENBA-PARITY.md).
//!
//! A save from OpenBA carries a tail (`unbanished_formats::save_tail`) and an `ext:<id>` entry in its
//! mod list for each extension the town was played under. Un-Banished does not have those
//! extensions yet, so it sorts each one:
//!
//! | [`Disposition`] | Meaning | On loading | On saving |
//! |---|---|---|---|
//! | `Keep` | The extension only adds state the player sets (a list, a ranking, a record) | No prompt | Its record is written back as it was |
//! | `Ignore` | It has no effect on how this game plays (speed, camera, a map already made) | No prompt | Left out |
//! | `Warn` | It changes how the town plays and is not built here yet, or is not known | The original's "mods missing" question | Left out, so the save does not claim rules the game did not apply |
//!
//! Host records (presentation) travel beside any kept extension record. A save that keeps no
//! extension record is written exactly as the original writes it.
//!
//! Deviation: the interop spec says a reader that does not know an extension must refuse the
//! town. Here the player is asked, as for a missing mod, and may go on.

use unbanished_formats::save::SavedMod;
use unbanished_formats::save_tail::{self, Record};

/// What to do with an extension this game does not implement (see the [module](self)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disposition {
    /// Only state the player sets: kept untouched.
    Keep,
    /// No effect on play here: dropped, with no question.
    Ignore,
    /// Changes play, or unknown: the player is asked, and it is dropped.
    Warn,
}

/// The extensions that only hold what the player sets.
const KEEP: &[&str] = &[
    "restricted_foods",
    "item_priority",
    "item_limits",
    "trader_request",
    "storage_filter",
    "tool_names",
    "family_tree",
    "map_overlays",
];

/// The extensions with no effect on how the town plays in this game: speed and threading work,
/// camera and display, the player's own limits, and what a finished map already shows.
const IGNORE: &[&str] = &[
    "fast_paths",
    "path_workers",
    "anim_batch",
    "walk_batch_grid",
    "spread_warmth",
    "drain_split",
    "better_camera",
    "high_limits",
    "river_channel",
    "terrain_edit",
    "town_screenshot",
    "renamed_mods",
];

/// How this game treats the extension `id`. An id that is on neither list is [`Disposition::Warn`].
pub fn disposition(id: &str) -> Disposition {
    if KEEP.contains(&id) {
        Disposition::Keep
    } else if IGNORE.contains(&id) {
        Disposition::Ignore
    } else {
        Disposition::Warn
    }
}

/// The prefix of the mod-list entry that stands for an extension.
const ENTRY_PREFIX: &str = "ext:";

/// The extension id of a save's mod entry, if the entry is an extension's (`ext:<id>`).
pub fn entry_id(m: &SavedMod) -> Option<&str> {
    m.file.strip_prefix(ENTRY_PREFIX)
}

/// Is this mod entry one the player is not asked about? True for an extension entry that
/// [`disposition`] says is kept or ignored.
pub fn is_quiet_entry(m: &SavedMod) -> bool {
    entry_id(m).is_some_and(|id| disposition(id) != Disposition::Warn)
}

/// The records of `raw`, the bytes after a save's last record. A tail that does not read is
/// logged and treated as none.
fn records(raw: &[u8]) -> Vec<Record> {
    match save_tail::parse(raw) {
        Ok(Some(tail)) => tail.records,
        Ok(None) => Vec::new(),
        Err(e) => {
            log::warn!("the save's tail was not read and will not be kept: {e}");
            Vec::new()
        }
    }
}

/// The tail to write for a save that was loaded with `raw` after its last record: the extension
/// records that are [`Disposition::Keep`], and the host records beside them. Empty when none are kept.
pub fn keep(raw: &[u8]) -> Vec<u8> {
    let kept: Vec<Record> = records(raw)
        .into_iter()
        .filter(|r| match r.kind {
            save_tail::KIND_EXTENSION => disposition(&r.id) == Disposition::Keep,
            _ => true,
        })
        .collect();
    save_tail::encode(&kept)
}

/// The ids of the extension records [`keep`] writes for `raw`.
pub fn kept_ids(raw: &[u8]) -> Vec<String> {
    records(&keep(raw))
        .into_iter()
        .filter(|r| r.kind == save_tail::KIND_EXTENSION)
        .map(|r| r.id)
        .collect()
}

/// The mod entries a save keeps from the ones it was loaded with: those of the extensions
/// [`keep`] still writes records for, so the entries and the tail agree.
pub fn kept_entries<'a>(loaded: &'a [SavedMod], raw: &[u8]) -> impl Iterator<Item = &'a SavedMod> {
    let ids = kept_ids(raw);
    loaded
        .iter()
        .filter(move |m| entry_id(m).is_some_and(|id| ids.iter().any(|k| k == id)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use unbanished_formats::save_tail::{FLAG_MUST_UNDERSTAND, KIND_EXTENSION, KIND_HOST};

    fn ext(id: &str) -> Record {
        Record {
            kind: KIND_EXTENSION,
            flags: FLAG_MUST_UNDERSTAND,
            id: id.into(),
            format_version: 1,
            payload: id.bytes().collect(),
        }
    }

    fn host(id: &str) -> Record {
        Record {
            kind: KIND_HOST,
            flags: 0,
            id: id.into(),
            format_version: 1,
            payload: vec![7],
        }
    }

    fn entry(id: &str) -> SavedMod {
        SavedMod {
            name: id.into(),
            file: format!("ext:{id}"),
            values: [0, 0x0100_07FF, 1],
        }
    }

    #[test]
    fn every_extension_is_sorted_once() {
        for id in KEEP {
            assert!(!IGNORE.contains(id), "{id} is on both lists");
        }
        assert_eq!(disposition("restricted_foods"), Disposition::Keep);
        assert_eq!(disposition("fast_paths"), Disposition::Ignore);
        assert_eq!(disposition("walk_on_ice"), Disposition::Warn);
        assert_eq!(disposition("an_extension_nobody_knows"), Disposition::Warn);
    }

    #[test]
    fn only_the_state_the_player_sets_is_kept() {
        let raw = save_tail::encode(&[
            ext("restricted_foods"),
            ext("walk_on_ice"),
            ext("fast_paths"),
            ext("family_tree"),
            host("toolbar"),
        ]);
        let kept = records(&keep(&raw));
        let ids: Vec<&str> = kept.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["restricted_foods", "family_tree", "toolbar"]);
        // the payloads are untouched
        assert_eq!(kept[0].payload, b"restricted_foods");
    }

    #[test]
    fn a_save_that_keeps_nothing_is_written_as_the_original_writes_it() {
        let raw = save_tail::encode(&[ext("walk_on_ice"), ext("recipe_skip"), host("toolbar")]);
        assert!(keep(&raw).is_empty());
        assert!(keep(&[]).is_empty());
    }

    #[test]
    fn a_tail_that_does_not_read_is_not_kept() {
        let mut raw = save_tail::encode(&[ext("restricted_foods")]);
        let n = raw.len();
        raw[n - 1] ^= 0xFF; // a bad checksum
        assert!(keep(&raw).is_empty());
    }

    #[test]
    fn keeping_is_stable() {
        let raw = save_tail::encode(&[ext("item_priority"), host("toolbar")]);
        let once = keep(&raw);
        assert_eq!(once, raw);
        assert_eq!(keep(&once), once);
    }

    #[test]
    fn the_player_is_asked_only_about_extensions_that_change_play() {
        assert!(is_quiet_entry(&entry("restricted_foods")));
        assert!(is_quiet_entry(&entry("fast_paths")));
        assert!(!is_quiet_entry(&entry("walk_on_ice")));
        // a real mod is never quiet
        let real = SavedMod {
            name: "A".into(),
            file: "A.pkm".into(),
            values: [0; 3],
        };
        assert!(!is_quiet_entry(&real));
    }

    #[test]
    fn the_entries_follow_the_records() {
        let raw = save_tail::encode(&[ext("restricted_foods"), ext("walk_on_ice")]);
        let loaded = vec![
            entry("restricted_foods"),
            entry("walk_on_ice"),
            entry("fast_paths"),
        ];
        let kept: Vec<&str> = kept_entries(&loaded, &raw)
            .map(|m| m.name.as_str())
            .collect();
        assert_eq!(kept, ["restricted_foods"]);
    }
}
