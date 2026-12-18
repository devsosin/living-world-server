use living_world_domain::character::Job;
use living_world_domain::ids::{ItemId, SkillId};
use serde_json::json;

use super::*;

#[test]
fn mastery_fill_quantizes_to_four_steps_and_never_reaches_one() {
    let cases = [
        (0.0, 0.0),
        (0.24, 0.0),
        (0.25, 0.25),
        (0.49, 0.25),
        (0.5, 0.5),
        (0.99, 0.75),
        (1.0, 0.75),
        (7.0, 0.75),
        (-1.0, 0.0),
    ];
    for (ratio, fill) in cases {
        assert_eq!(MasteryFill::from_ratio(ratio).value(), fill, "{ratio}");
    }
}

#[test]
fn skill_progress_omits_fill_at_max_mastery_and_has_no_counters() {
    let progress = SkillProgress {
        skill: SkillId::new("guard"),
        mastery: 5,
        fill: None,
    };
    assert_eq!(
        serde_json::to_value(progress).unwrap(),
        json!({ "skill": "guard", "mastery": 5 })
    );
}

#[test]
fn skill_requirements_serialize_as_a_stat_map() {
    let def = SkillDef {
        id: SkillId::new("power_strike"),
        name: "강타".into(),
        kind: SkillKind::Active,
        description: String::new(),
        requirements: [(StatKey::Attack, 10)].into(),
        mastery_effects: Vec::new(),
        icon: None,
        hint: None,
        learned: true,
        usable: true,
        requires_weapon: None,
    };
    assert_eq!(
        serde_json::to_value(def).unwrap()["requirements"],
        json!({ "attack": 10 })
    );
}

#[test]
fn skill_def_learned_defaults_to_true_and_icon_is_optional() {
    let old: SkillDef =
        serde_json::from_value(json!({ "id": "guard", "name": "방어", "kind": "active" })).unwrap();
    assert!(old.learned);
    assert_eq!(old.icon, None);
    let seen = SkillDef {
        learned: false,
        icon: Some("55238e32b3c3".into()),
        ..old
    };
    let value = serde_json::to_value(&seen).unwrap();
    assert_eq!(value["learned"], json!(false));
    assert_eq!(value["icon"], json!("55238e32b3c3"));
    assert_eq!(serde_json::from_value::<SkillDef>(value).unwrap(), seen);
}

#[test]
fn legacy_adventurer_maps_to_the_adventurer_wire_job() {
    assert_eq!(
        CharacterJob::from(Job::Adventurer),
        CharacterJob::Adventurer
    );
    assert_eq!(
        serde_json::to_value(CharacterJob::Merchant).unwrap(),
        json!("merchant")
    );
}

#[test]
fn ranger_job_and_bow_family_exist_and_starting_weapon_option_has_no_job() {
    use crate::item::WeaponType;
    assert_eq!(
        serde_json::to_value(CharacterJob::Ranger).unwrap(),
        json!("ranger")
    );
    assert_eq!(serde_json::to_value(WeaponType::Bow).unwrap(), json!("bow"));
    let option = StartingWeaponOption {
        item: ItemId::new("hunting_bow"),
        weapon_type: WeaponType::Bow,
    };
    assert_eq!(
        serde_json::to_value(option).unwrap(),
        json!({ "item": "hunting_bow", "weapon_type": "bow" })
    );
}
