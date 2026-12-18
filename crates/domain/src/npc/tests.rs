use super::*;
use crate::character::Job;
use crate::ids::{FactionId, LocationId, NpcId};
use crate::world::{StaticWorld, WorldError, static_world};

fn world() -> StaticWorld {
    static_world().unwrap()
}

fn npc<'a>(world: &'a StaticWorld, id: &str) -> &'a NpcDef {
    world.npcs.iter().find(|npc| npc.id.0 == id).unwrap()
}

#[test]
fn the_builtin_world_has_five_key_npcs_with_unique_places_and_roles() {
    let world = world();
    let ids: Vec<_> = world.npcs.iter().map(|npc| npc.id.0.as_str()).collect();
    assert_eq!(
        ids,
        [
            "class_instructor",
            "gate_captain",
            "gate_innkeeper",
            "merchant_broker",
            "redfang_scout_chief"
        ]
    );
    let instructor = npc(&world, "class_instructor");
    assert_eq!(instructor.role, NpcRole::ClassInstructor);
    assert_eq!(instructor.location, LocationId::new("gate"));
    assert_eq!(instructor.faction, Some(FactionId::new("arden_kingdom")));
}

#[test]
fn every_npc_has_a_start_node_and_a_way_to_end_the_talk() {
    for npc in &world().npcs {
        let start = npc.node(START_NODE).unwrap();
        assert!(!start.choices.is_empty(), "{}", npc.id.0);
        assert!(
            npc.dialogue
                .iter()
                .flat_map(|node| &node.choices)
                .any(|choice| choice.next.is_none()),
            "{}: 끝낼 수 있는 선택지가 없다",
            npc.id.0
        );
    }
}

#[test]
fn only_the_instructor_binds_choices_to_class_actions() {
    let world = world();
    for npc in &world.npcs {
        let has_action = npc
            .dialogue
            .iter()
            .flat_map(|node| &node.choices)
            .any(|choice| choice.action.is_some());
        let expected = matches!(npc.id.0.as_str(), "class_instructor" | "gate_captain");
        assert_eq!(has_action, expected, "{}", npc.id.0);
    }
    // 경비 대장의 선택지는 직업이 아니라 이벤트(`gate_patrol`)만 완료한다.
    let patrol = npc(&world, "gate_captain").node("patrol").unwrap();
    assert_eq!(
        patrol.choice("accept_patrol").unwrap().action,
        Some(ChoiceAction::CompleteEvent {
            event: "gate_patrol".to_owned()
        })
    );
    let offers = npc(&world, "class_instructor").node("offers").unwrap();
    assert_eq!(
        offers.choice("pick_warrior").unwrap().action,
        Some(ChoiceAction::ChooseClass {
            class: Job::Warrior
        })
    );
    assert_eq!(
        offers.choice("advance_merchant").unwrap().action,
        Some(ChoiceAction::AdvanceClass {
            class: Job::Merchant
        })
    );
}

#[test]
fn npc_lookup_by_place_is_in_id_order_and_stable() {
    let world = world();
    let at_gate: Vec<_> = world
        .npcs
        .iter()
        .filter(|npc| npc.location.0 == "gate")
        .map(|npc| npc.id.0.as_str())
        .collect();
    assert_eq!(
        at_gate,
        ["class_instructor", "gate_captain", "gate_innkeeper"]
    );
    assert_eq!(static_world().unwrap().npcs, world.npcs);
}

#[test]
fn a_broken_dialogue_tree_is_rejected() {
    let mut broken = world();
    broken.npcs[0].dialogue[0].choices[0].next = Some("missing".into());
    assert!(matches!(broken.validate(), Err(WorldError::InvalidNpc(_))));

    let mut broken = world();
    broken.npcs[0].dialogue.retain(|node| node.id != START_NODE);
    assert!(matches!(broken.validate(), Err(WorldError::InvalidNpc(_))));

    let mut broken = world();
    let dup = broken.npcs[0].dialogue[0].choices[0].clone();
    broken.npcs[0].dialogue[0].choices.push(dup);
    assert!(matches!(broken.validate(), Err(WorldError::InvalidNpc(_))));
}

#[test]
fn bad_place_faction_duplicate_or_class_action_is_rejected() {
    let mut broken = world();
    broken.npcs[1].location = LocationId::new("nowhere");
    assert!(matches!(
        broken.validate(),
        Err(WorldError::UnknownReference { .. })
    ));

    let mut broken = world();
    broken.npcs[1].faction = Some(FactionId::new("nobody"));
    assert!(matches!(
        broken.validate(),
        Err(WorldError::UnknownReference { .. })
    ));

    let mut broken = world();
    broken.npcs[1].id = NpcId::new("class_instructor");
    assert!(matches!(
        broken.validate(),
        Err(WorldError::Duplicate { .. })
    ));

    // 기본 직업 행동이 전직 직업을 가리키면 거부한다.
    let mut broken = world();
    broken.npcs[0].dialogue[3].choices[0].action = Some(ChoiceAction::ChooseClass {
        class: Job::Merchant,
    });
    assert!(matches!(broken.validate(), Err(WorldError::InvalidNpc(_))));
}

#[test]
fn the_instructor_greets_by_affinity_band_and_strangers_get_the_start_node() {
    use super::AffinityBand;
    let w = world();
    let heidel = npc(&w, "class_instructor");
    assert_eq!(heidel.greeting(AffinityBand::Stranger), None);
    let acquaintance = heidel.greeting(AffinityBand::Acquaintance).unwrap();
    assert!(heidel.greeting(AffinityBand::Disciple).is_some());
    assert_ne!(
        heidel.greeting(AffinityBand::Disciple).unwrap(),
        acquaintance
    );
    // 구간 사이는 아래 구간의 인사를 쓰고, 인사가 없는 NPC 는 늘 `None` 이다.
    assert_eq!(AffinityBand::of(19), AffinityBand::Stranger);
    assert_eq!(AffinityBand::of(20), AffinityBand::Acquaintance);
    assert_eq!(AffinityBand::of(49), AffinityBand::Acquaintance);
    assert_eq!(AffinityBand::of(50), AffinityBand::Trusted);
    assert_eq!(AffinityBand::of(80), AffinityBand::Disciple);
    assert_eq!(AffinityBand::of(100), AffinityBand::Disciple);
    assert_eq!(
        npc(&w, "gate_captain").greeting(AffinityBand::Disciple),
        None
    );
}

#[test]
fn every_key_npc_has_a_valid_persona_with_one_tone_and_facts() {
    let world = world();
    for npc in &world.npcs {
        let persona = npc
            .persona
            .as_ref()
            .unwrap_or_else(|| panic!("{}", npc.id.0));
        persona.validate().unwrap();
        assert_ne!(persona.tone, SpeechTone::Dialect, "{}", npc.id.0);
    }
    let innkeeper = npc(&world, "gate_innkeeper").persona.as_ref().unwrap();
    assert_eq!(innkeeper.talkativeness, Talkativeness::High);
    let captain = npc(&world, "gate_captain").persona.as_ref().unwrap();
    assert_eq!(captain.talkativeness, Talkativeness::Low);
}

#[test]
fn a_persona_without_facts_or_with_blank_entries_is_invalid() {
    let mut persona = npc(&world(), "gate_captain").persona.clone().unwrap();
    persona.facts.clear();
    assert!(persona.validate().is_err());
    persona.facts = vec!["  ".into()];
    assert!(persona.validate().is_err());
    persona.facts = vec!["사실".into()];
    persona.tone_note = String::new();
    assert!(persona.validate().is_err());
}
