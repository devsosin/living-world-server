use serde_json::json;

use super::*;
use crate::character::{ClassKind, ClassRequirement, Job, class_def};
use crate::world::{
    CatalogRow, canonical_seed, catalog_tables, parse_seed, seed_rows, static_world,
    static_world_from_rows,
};

#[test]
fn every_seed_file_is_in_canonical_form() {
    for table in catalog_tables() {
        let rows = parse_seed(table, table.seed).unwrap();
        assert_eq!(
            canonical_seed(table, &rows),
            table.seed,
            "{} 시드가 정규형이 아니다: `cargo run -p catalog-fmt`",
            table.name
        );
    }
}

#[test]
fn seed_rows_are_sorted_and_cover_the_split_tables() {
    let rows = seed_rows().unwrap();
    let counts: Vec<(&str, usize)> = rows.iter().map(|(k, v)| (k.as_str(), v.len())).collect();
    assert_eq!(
        counts,
        [
            ("classes", 7),
            ("drop_tables", 8),
            ("dungeons", 5),
            ("items", 30),
            ("npcs", 5),
            ("scenes", 15),
            ("shops", 3),
            ("skills", 12),
            ("species", 8),
            ("taverns", 2),
            ("training", 8),
            ("training_stages", 1),
            ("unit_jobs", 12),
            ("variant_titles", 9),
            ("variant_traits", 9)
        ]
    );
    for list in rows.values() {
        assert!(list.windows(2).all(|pair| pair[0].id < pair[1].id));
    }
}

#[test]
fn canonical_form_fixes_key_order_and_one_row_per_line() {
    let table = &catalog_tables()[1];
    let rows = vec![
        CatalogRow {
            id: "b".into(),
            data: json!({"zeta": [1, {"y": 2.5, "x": null}], "id": "b", "alpha": "한글"}),
        },
        CatalogRow {
            id: "a".into(),
            data: json!({"value": 3, "id": "a"}),
        },
    ];
    assert_eq!(
        canonical_seed(table, &rows),
        "[\n{\"id\":\"a\",\"value\":3},\n{\"id\":\"b\",\"alpha\":\"한글\",\"zeta\":[1,{\"x\":null,\"y\":2.5}]}\n]\n"
    );
}

#[test]
fn duplicate_or_missing_ids_are_rejected() {
    let table = &catalog_tables()[1];
    assert!(matches!(
        parse_seed(table, r#"[{"id":"a"},{"id":"a"}]"#),
        Err(WorldError::Duplicate { .. })
    ));
    assert!(parse_seed(table, r#"[{"name":"a"}]"#).is_err());
    assert!(parse_seed(table, r#"{"id":"a"}"#).is_err());
}

#[test]
fn class_rows_carry_typed_requirements_and_unknown_types_are_rejected() {
    let world = static_world().unwrap();
    assert_eq!(world.classes.len(), 7);
    let warrior = class_def(&world.classes, Job::Warrior);
    assert_eq!(warrior.unwrap().requirements.len(), 2);

    let mut rows = seed_rows().unwrap();
    let classes = rows.get_mut("classes").unwrap();
    classes[0].data["requirements"] = json!([{"type": "moon_phase", "value": 1}]);
    assert!(static_world_from_rows(&rows).is_err());

    let mut rows = seed_rows().unwrap();
    rows.get_mut("classes").unwrap()[0].data["requirements"] =
        json!([{"type": "skill_discovered", "skill": "no_such_skill"}]);
    assert!(matches!(
        static_world_from_rows(&rows),
        Err(WorldError::UnknownReference { .. })
    ));

    let mut rows = seed_rows().unwrap();
    rows.get_mut("classes").unwrap().pop();
    assert!(matches!(
        static_world_from_rows(&rows),
        Err(WorldError::InvalidClass(_))
    ));
}

#[test]
fn variant_rows_reject_unknown_effect_types_species_and_skills() {
    let mut rows = seed_rows().unwrap();
    rows.get_mut("variant_traits").unwrap().push(CatalogRow {
        id: "teleport".into(),
        data: json!({"id": "teleport", "species": "wolf", "name": "순간이동", "description": "", "effects": [{"type": "teleport"}]}),
    });
    assert!(static_world_from_rows(&rows).is_err());

    let bad = |species: &str, skill: &str| {
        let mut rows = seed_rows().unwrap();
        rows.get_mut("variant_traits").unwrap().push(CatalogRow {
            id: "extra".into(),
            data: json!({"id": "extra", "species": species, "name": "추가", "description": "{}",
                "effects": [{"type": "skill_power", "skill": skill, "percent": 5}]}),
        });
        static_world_from_rows(&rows)
    };
    assert!(bad("wolf", "pack_hunt").is_ok());
    assert!(matches!(
        bad("dragon", "pack_hunt"),
        Err(WorldError::UnknownReference { .. })
    ));
    assert!(matches!(
        bad("wolf", "fireball"),
        Err(WorldError::UnknownReference { .. })
    ));
}

#[test]
fn the_sample_event_job_requires_an_event_that_an_npc_choice_completes() {
    let world = static_world().unwrap();
    let sentinel = class_def(&world.classes, Job::Sentinel).unwrap();
    assert_eq!(
        sentinel.requirements,
        [ClassRequirement::EventCompleted {
            event: "gate_patrol".to_owned()
        }]
    );
    assert!(sentinel.kind == ClassKind::Advanced);
    // 이벤트를 끝내 주는 NPC 선택지가 없으면 시작 실패로 알린다.
    let mut rows = seed_rows().unwrap();
    rows.get_mut("classes")
        .unwrap()
        .iter_mut()
        .find(|row| row.id == "sentinel")
        .unwrap()
        .data["requirements"] = json!([{"type": "event_completed", "event": "no_such_event"}]);
    assert!(matches!(
        static_world_from_rows(&rows),
        Err(WorldError::InvalidClass(_))
    ));
}

#[test]
fn stat_and_passive_requirements_load_and_bad_passives_are_rejected() {
    let set = |requirements: serde_json::Value| {
        let mut rows = seed_rows().unwrap();
        rows.get_mut("classes")
            .unwrap()
            .iter_mut()
            .find(|row| row.id == "sentinel")
            .unwrap()
            .data["requirements"] = requirements;
        static_world_from_rows(&rows)
    };
    let ok = set(json!([
        {"type": "stat_base_at_least", "stat": "str", "min": 12},
        {"type": "passive_at_least", "passive": "toughness", "level": 3}
    ]));
    assert!(ok.is_ok());
    assert!(matches!(
        set(json!([{"type": "passive_at_least", "passive": "nope", "level": 2}])),
        Err(WorldError::UnknownReference { .. })
    ));
    assert!(matches!(
        set(json!([{"type": "passive_at_least", "passive": "walking", "level": 9}])),
        Err(WorldError::InvalidClass(_))
    ));
    assert!(set(json!([{"type": "stat_base_at_least", "stat": "sense", "min": 1}])).is_err());
}
