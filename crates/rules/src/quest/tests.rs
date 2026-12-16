use living_world_domain::ids::NpcId;
use living_world_domain::npc::NpcRole;
use living_world_domain::quest::QuestLog;
use living_world_domain::time::GameTime;

use super::*;

fn captain() -> NpcId {
    NpcId::new("gate_captain")
}

fn ids(templates: Vec<&'static QuestTemplate>) -> Vec<&'static str> {
    templates.into_iter().map(|template| template.id).collect()
}

#[test]
fn there_are_at_most_three_templates_and_each_offer_states_its_own_numbers() {
    assert_eq!(TEMPLATES.len(), 3);
    for template in &TEMPLATES {
        assert!(template.offer.contains(&template.goal.to_string()) || template.goal == 1);
        assert!(template.offer.contains(&template.reward_gold.to_string()));
        assert!(offer_text_ok(template, template.offer));
    }
}

#[test]
fn only_templates_for_the_role_and_level_are_offered_in_table_order() {
    let log = QuestLog::default();
    let now = GameTime(0);
    assert_eq!(
        ids(eligible(&captain(), NpcRole::Watch, 1, &log, now)),
        ["patrol_beasts"]
    );
    assert_eq!(
        ids(eligible(&captain(), NpcRole::Watch, 3, &log, now)),
        ["patrol_beasts", "clear_dungeon"]
    );
    assert_eq!(
        ids(eligible(&captain(), NpcRole::Innkeeper, 1, &log, now)),
        ["errand_post"]
    );
    assert!(eligible(&captain(), NpcRole::ClassInstructor, 9, &log, now).is_empty());
}

#[test]
fn an_active_quest_a_finished_template_and_a_cooldown_each_stop_the_offer() {
    let now = GameTime(0);
    let mut log = QuestLog::default();
    log.done.push("patrol_beasts".into());
    assert!(eligible(&captain(), NpcRole::Watch, 1, &log, now).is_empty());
    let mut busy = QuestLog::default();
    busy.accept("errand_post", &NpcId::new("gate_innkeeper"), 1);
    assert!(eligible(&captain(), NpcRole::Watch, 5, &busy, now).is_empty());
    let mut cooling = QuestLog::default();
    cooling.cool_down(&captain(), GameTime(COOLDOWN_SECONDS));
    assert!(eligible(&captain(), NpcRole::Watch, 5, &cooling, now).is_empty());
    assert!(
        !eligible(
            &captain(),
            NpcRole::Watch,
            5,
            &cooling,
            GameTime(COOLDOWN_SECONDS)
        )
        .is_empty()
    );
}

#[test]
fn events_count_only_for_the_matching_kind_and_place() {
    assert!(counts(QuestKind::WinBattles, QuestEvent::BattleWon));
    assert!(!counts(QuestKind::WinBattles, QuestEvent::DungeonCleared));
    assert!(counts(
        QuestKind::ReachPlace("merchant_post"),
        QuestEvent::Arrived("merchant_post")
    ));
    assert!(!counts(
        QuestKind::ReachPlace("merchant_post"),
        QuestEvent::Arrived("gate")
    ));
    assert!(counts(QuestKind::ClearDungeon, QuestEvent::DungeonCleared));
}

#[test]
fn invented_numbers_empty_and_long_ai_wording_are_rejected() {
    let template = template("patrol_beasts").unwrap();
    assert!(offer_text_ok(
        template,
        "짐승이 늘었다. 3번 이기면 30골드를 주지."
    ));
    assert!(!offer_text_ok(
        template,
        "짐승 3마리를 잡으면 300골드를 주지."
    ));
    assert!(!offer_text_ok(template, "   "));
    assert!(!offer_text_ok(template, &"가".repeat(MAX_OFFER_CHARS + 1)));
}
