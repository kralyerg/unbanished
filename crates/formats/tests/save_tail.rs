//! A save's tail (another engine's state after the last record) is read, kept and written back
//! (`save-game/*.sav`, local only). A retail save has none and is written exactly as before.

use unbanished_formats::save::Save;
use unbanished_formats::save_tail::{
    self, Record, FLAG_MUST_UNDERSTAND, KIND_EXTENSION, KIND_HOST,
};
use unbanished_formats::savegame::GameState;

fn saves() -> Vec<(String, Vec<u8>)> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../save-game");
    let Ok(entries) = std::fs::read_dir(dir) else {
        eprintln!("no saves; skipping");
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "sav") {
            let save = Save::parse(&std::fs::read(&path).unwrap()).unwrap();
            out.push((
                path.file_name().unwrap().to_string_lossy().into_owned(),
                save.state,
            ));
        }
    }
    out
}

fn tail() -> Vec<u8> {
    save_tail::encode(&[
        Record {
            kind: KIND_EXTENSION,
            flags: FLAG_MUST_UNDERSTAND,
            id: "restricted_foods".into(),
            format_version: 1,
            payload: vec![1, 0, 0, 0, 2, 9, 9],
        },
        Record {
            kind: KIND_HOST,
            flags: 0,
            id: "toolbar".into(),
            format_version: 1,
            payload: vec![0, 24, 0, 0, 0, 120, 0, 0, 0, 0, 0, 0, 0],
        },
    ])
}

#[test]
fn a_save_is_written_back_with_its_tail() {
    for (name, state) in saves() {
        let g = GameState::decode(&state).unwrap_or_else(|e| panic!("{name}: {e}"));
        eprintln!("{name}: {} bytes after the last record", g.tail.len());
        // whatever the save carries is written back byte for byte
        assert_eq!(g.encode().unwrap(), state, "{name}: round trip");
        if !g.tail.is_empty() {
            match save_tail::parse(&g.tail) {
                Ok(Some(t)) => {
                    let ids: Vec<&str> = t.records.iter().map(|r| r.id.as_str()).collect();
                    eprintln!("{name}: a tail of {} records: {ids:?}", t.records.len());
                }
                other => eprintln!("{name}: a tail that does not read as one: {other:?}"),
            }
        }
    }
}

#[test]
fn a_tail_added_to_a_save_rides_through() {
    for (name, state) in saves() {
        let g = GameState::decode(&state).unwrap_or_else(|e| panic!("{name}: {e}"));
        if !g.tail.is_empty() {
            continue; // already carries one: tested above
        }
        let mut with_tail = state.clone();
        with_tail.extend_from_slice(&tail());
        let h = GameState::decode(&with_tail).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(h.tail, tail(), "{name}: the tail is read");
        let again = h.encode().unwrap();
        assert_eq!(again, with_tail, "{name}: the tail is written back");
        // and the town itself reads the same with and without it
        assert_eq!(h.seed, g.seed);
        assert_eq!(h.town_name, g.town_name);
        assert_eq!(h.entities.len(), g.entities.len());
    }
}
