use std::collections::BTreeMap;
use std::slice;

use living_world_domain::world::{CatalogRow, CatalogRows, catalog_tables, seed_rows};
use serde_json::json;

use super::*;

fn stored_from(seed: &CatalogRows) -> BTreeMap<String, Vec<StoredRow>> {
    seed.iter()
        .map(|(table, rows)| {
            let rows = rows
                .iter()
                .map(|row| StoredRow {
                    id: row.id.clone(),
                    data: row.data.clone(),
                    version: 1,
                    retired: false,
                })
                .collect();
            (table.clone(), rows)
        })
        .collect()
}

fn row(id: &str, value: i32) -> CatalogRow {
    CatalogRow {
        id: id.into(),
        data: json!({"id": id, "value": value}),
    }
}

#[test]
fn the_same_seed_plans_no_changes() {
    let seed = seed_rows().unwrap();
    assert!(plan(catalog_tables(), &seed, &stored_from(&seed)).is_empty());
}

#[test]
fn an_empty_store_inserts_every_seed_row() {
    let seed = seed_rows().unwrap();
    let total: usize = seed.values().map(Vec::len).sum();
    let changes = plan(catalog_tables(), &seed, &BTreeMap::new());
    assert_eq!(changes.len(), total);
    assert!(changes.iter().all(|c| c.op == ChangeOp::Insert));
}

#[test]
fn one_edited_row_is_one_update_with_before_and_after() {
    let mut seed = seed_rows().unwrap();
    let stored = stored_from(&seed);
    seed.get_mut("items").unwrap()[0].data["value"] = json!(9999);
    let changes = plan(catalog_tables(), &seed, &stored);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].op, ChangeOp::Update);
    assert_eq!(changes[0].table, "items");
    assert_ne!(changes[0].before, changes[0].after);
}

#[test]
fn a_row_missing_from_the_seed_is_retired_not_deleted_and_comes_back_as_update() {
    let mut seed = seed_rows().unwrap();
    let mut stored = stored_from(&seed);
    let gone = seed.get_mut("skills").unwrap().remove(0);
    let changes = plan(catalog_tables(), &seed, &stored);
    assert_eq!(changes.len(), 1);
    assert_eq!(
        (changes[0].op, changes[0].id.as_str()),
        (ChangeOp::Retire, gone.id.as_str())
    );
    assert_eq!(changes[0].after, None);

    let retired = &mut stored.get_mut("skills").unwrap()[0];
    retired.retired = true;
    assert!(
        plan(catalog_tables(), &seed, &stored).is_empty(),
        "이미 은퇴한 행은 다시 은퇴하지 않는다"
    );
    seed.get_mut("skills").unwrap().insert(0, gone);
    let back = plan(catalog_tables(), &seed, &stored);
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].op, ChangeOp::Update);
}

#[test]
fn changes_come_in_table_then_id_order() {
    let table = &catalog_tables()[1];
    let seed: CatalogRows = [(table.name.to_owned(), vec![row("a", 1), row("b", 1)])].into();
    let stored: BTreeMap<String, Vec<StoredRow>> = [(
        table.name.to_owned(),
        vec![StoredRow {
            id: "z".into(),
            data: json!({"id": "z"}),
            version: 3,
            retired: false,
        }],
    )]
    .into();
    let ids: Vec<(String, ChangeOp)> = plan(slice::from_ref(table), &seed, &stored)
        .into_iter()
        .map(|c| (c.id, c.op))
        .collect();
    assert_eq!(
        ids,
        [
            ("a".into(), ChangeOp::Insert),
            ("b".into(), ChangeOp::Insert),
            ("z".into(), ChangeOp::Retire)
        ]
    );
}

#[test]
fn content_hash_depends_on_content_only() {
    let seed = seed_rows().unwrap();
    let hash = content_hash(catalog_tables(), &seed);
    assert_eq!(hash.len(), 64);
    assert_eq!(hash, content_hash(catalog_tables(), &seed_rows().unwrap()));
    let mut other = seed;
    other.get_mut("items").unwrap()[0].data["value"] = json!(1234);
    assert_ne!(hash, content_hash(catalog_tables(), &other));
}

fn snapshot_with_retired(table: &str) -> CatalogSnapshot {
    let live = StoredRow {
        id: "a".into(),
        data: json!({"id": "a"}),
        version: 1,
        retired: false,
    };
    let old = StoredRow {
        id: "b".into(),
        data: json!({"id": "b"}),
        version: 2,
        retired: true,
    };
    CatalogSnapshot {
        catalog_version: 3,
        content_hash: String::new(),
        tables: [(table.to_owned(), vec![old, live])].into(),
    }
}

#[test]
fn retired_definitions_stay_for_saved_references_but_not_shops_taverns_or_dungeons() {
    for table in ["species", "items", "skills", "unit_jobs"] {
        let ids: Vec<String> = snapshot_with_retired(table).world_rows()[table]
            .iter()
            .map(|row| row.id.clone())
            .collect();
        assert_eq!(ids, ["a", "b"], "{table}");
    }
    for table in ["shops", "taverns", "npcs", "dungeons", "drop_tables"] {
        let ids: Vec<String> = snapshot_with_retired(table).world_rows()[table]
            .iter()
            .map(|row| row.id.clone())
            .collect();
        assert_eq!(ids, ["a"], "{table}");
    }
}

#[test]
fn short_hash_is_the_first_twelve_hex_digits_of_sha256() {
    // sha256("abc") = ba7816bf8f01cfea414140de5dae2223…
    assert_eq!(super::short_hash(b"abc"), "ba7816bf8f01");
}
