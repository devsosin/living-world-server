use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{CodexIndex, CodexTable};

fn roundtrip<T: Serialize + DeserializeOwned>(file: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/codex")
        .join(file);
    let value: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let parsed: T = serde_json::from_value(value.clone()).unwrap_or_else(|e| panic!("{file}: {e}"));
    assert_eq!(serde_json::to_value(&parsed).unwrap(), value, "{file}");
}

#[test]
fn codex_fixtures_roundtrip() {
    roundtrip::<CodexIndex>("index.json");
    roundtrip::<CodexTable>("table_species.json");
    roundtrip::<CodexTable>("table_items.json");
}

#[test]
fn every_codex_fixture_is_registered() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/codex");
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["index.json", "table_items.json", "table_species.json"]
    );
}
