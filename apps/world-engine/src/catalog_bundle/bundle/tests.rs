use living_world_domain::world::static_world;

use super::*;

fn items() -> Vec<Item> {
    static_world().unwrap().items
}

#[test]
fn the_same_items_give_the_same_version_in_any_order() {
    let mut reversed = items();
    reversed.reverse();
    let first = ItemBundle::build(&items());
    let second = ItemBundle::build(&reversed);
    assert_eq!(first.version(), second.version());
    assert_eq!(first.body(), second.body());
}

#[test]
fn changing_a_seed_value_changes_the_version_and_file_name() {
    let before = ItemBundle::build(&items());
    let mut changed = items();
    changed[0].value += 1;
    let after = ItemBundle::build(&changed);
    assert_ne!(before.version(), after.version());
    assert_ne!(before.file_name(), after.file_name());
    let mut renamed = items();
    renamed[0].name.push('!');
    assert_ne!(before.version(), ItemBundle::build(&renamed).version());
}

#[test]
fn the_version_is_twelve_hex_digits_and_names_the_file() {
    let bundle = ItemBundle::build(&items());
    assert_eq!(bundle.version().len(), 12);
    assert!(bundle.version().bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(
        bundle.file_name(),
        format!("items.{}.json", bundle.version())
    );
}

#[test]
fn the_index_points_at_the_bundle_and_carries_the_versions() {
    let bundle = ItemBundle::build(&items());
    let index: CatalogIndex = serde_json::from_slice(bundle.index()).unwrap();
    assert_eq!(index.catalog_version, bundle.version());
    assert_eq!(index.items, bundle.file_name());
    assert_eq!(index.protocol_version, PROTOCOL_VERSION);
    assert_eq!(index.rule_version, RULE_VERSION);
}

#[test]
fn the_body_lists_every_seed_item_in_id_order() {
    let bundle = ItemBundle::build(&items());
    let body: serde_json::Value = serde_json::from_slice(bundle.body()).unwrap();
    let ids: Vec<&str> = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(ids, sorted);
    assert_eq!(ids.len(), items().len());
}
