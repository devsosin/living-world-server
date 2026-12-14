use living_world_domain::character::Job;
use living_world_domain::ids::SkillId;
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
    };
    assert_eq!(
        serde_json::to_value(def).unwrap()["requirements"],
        json!({ "attack": 10 })
    );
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
