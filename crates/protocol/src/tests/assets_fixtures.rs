//! `fixtures/assets/`: 자산 이름(`art`, `scene`)과 카탈로그 번들 계약 (design/30, SRV-147·148). 클라이언트 목과 공유한다.

use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::catalog_index::CatalogIndex;
use crate::snapshot::{Catalog, NearbyView, SceneView};

fn files() -> Vec<(String, Value)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/assets");
    let mut paths: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let value = serde_json::from_str(&fs::read_to_string(&path).unwrap())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            (name, value)
        })
        .collect()
}

fn roundtrip<T: Serialize + DeserializeOwned>(name: &str, value: &Value) {
    let parsed: T = serde_json::from_value(value.clone()).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(&serde_json::to_value(&parsed).unwrap(), value, "{name}");
}

#[test]
fn every_assets_fixture_roundtrips_as_its_contract_type() {
    for (name, value) in files() {
        match name.as_str() {
            "scene_view" => roundtrip::<SceneView>(&name, &value),
            "nearby_view_art" => roundtrip::<NearbyView>(&name, &value),
            "catalog_index" => roundtrip::<CatalogIndex>(&name, &value),
            "catalog_bundled" => roundtrip::<Catalog>(&name, &value),
            other => panic!("분류되지 않은 fixture: {other}"),
        }
    }
}

#[test]
fn the_nearby_art_fixture_carries_art_on_one_entry_only() {
    let (_, value) = files()
        .into_iter()
        .find(|(name, _)| name == "nearby_view_art")
        .unwrap();
    let view: NearbyView = serde_json::from_value(value).unwrap();
    assert_eq!(view.entries[0].art.as_deref(), Some("nearby_monster_group"));
    assert_eq!(view.entries[1].art, None);
}

#[test]
fn a_bundled_catalog_has_no_items_key() {
    let (_, value) = files()
        .into_iter()
        .find(|(name, _)| name == "catalog_bundled")
        .unwrap();
    assert!(value.get("items").is_none());
    let catalog: Catalog = serde_json::from_value(value).unwrap();
    assert!(catalog.items.is_empty());
}
