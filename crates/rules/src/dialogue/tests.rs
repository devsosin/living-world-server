use living_world_domain::character::Job;
use living_world_domain::npc::{ChoiceAction, NpcDef};
use living_world_domain::world::static_world;

use super::*;

fn instructor() -> NpcDef {
    static_world()
        .unwrap()
        .npcs
        .into_iter()
        .find(|npc| npc.id.0 == "class_instructor")
        .unwrap()
}

fn everything(_: &ChoiceAction) -> bool {
    true
}

fn nothing(_: &ChoiceAction) -> bool {
    false
}

#[test]
fn a_dialogue_starts_at_the_start_node() {
    let npc = instructor();
    assert_eq!(start(&npc).unwrap().id, "start");
}

#[test]
fn choices_bound_to_actions_are_hidden_unless_allowed() {
    let npc = instructor();
    let node = npc.node("offers").unwrap();
    let ids = |allowed: fn(&ChoiceAction) -> bool| -> Vec<&str> {
        offered(node, allowed)
            .into_iter()
            .map(|choice| choice.id.as_str())
            .collect()
    };
    assert_eq!(ids(nothing), ["back"]);
    assert_eq!(ids(everything).len(), 6);
    let only_warrior = |action: &ChoiceAction| {
        matches!(
            action,
            ChoiceAction::ChooseClass {
                class: Job::Warrior
            }
        )
    };
    let shown: Vec<_> = offered(node, only_warrior)
        .into_iter()
        .map(|choice| choice.id.as_str())
        .collect();
    assert_eq!(shown, ["pick_warrior", "back"]);
}

#[test]
fn advancing_follows_next_and_reports_the_bound_action() {
    let npc = instructor();
    let step = advance(&npc, "start", "about_classes", nothing).unwrap();
    assert_eq!(step.next.unwrap().id, "classes");
    assert_eq!(step.choice.action, None);

    let step = advance(&npc, "offers", "pick_mage", everything).unwrap();
    assert_eq!(
        step.choice.action,
        Some(ChoiceAction::ChooseClass { class: Job::Mage })
    );
    assert_eq!(step.next.unwrap().id, "chosen");
}

#[test]
fn a_choice_without_next_ends_the_dialogue() {
    let npc = instructor();
    let step = advance(&npc, "start", "bye", nothing).unwrap();
    assert!(step.next.is_none());
}

#[test]
fn hidden_unknown_or_misplaced_choices_are_rejected() {
    let npc = instructor();
    assert_eq!(
        advance(&npc, "offers", "pick_mage", nothing).unwrap_err(),
        DialogueError::ChoiceNotOffered
    );
    assert_eq!(
        advance(&npc, "start", "pick_mage", everything).unwrap_err(),
        DialogueError::ChoiceNotOffered
    );
    assert_eq!(
        advance(&npc, "nowhere", "bye", everything).unwrap_err(),
        DialogueError::UnknownNode
    );
}

#[test]
fn the_same_input_gives_the_same_result() {
    let npc = instructor();
    assert_eq!(
        advance(&npc, "start", "about_classes", nothing),
        advance(&npc, "start", "about_classes", nothing)
    );
}
