use living_world_domain::character::SECONDS_PER_DAY;
use living_world_domain::ids::NpcId;
use living_world_domain::npc::{NpcAffinity, NpcRole};
use living_world_domain::quest::QuestLog;
use living_world_domain::time::GameTime;

use super::*;

fn captain() -> NpcId {
    NpcId::new("gate_captain")
}

fn ids(templates: Vec<&'static QuestTemplate>) -> Vec<&'static str> {
    templates.into_iter().map(|template| template.id).collect()
}

/// 창 밖·호감도 0 인 평범한 사정.
fn plain(role: NpcRole, level: u32, log: &QuestLog, now: GameTime) -> Vec<&'static QuestTemplate> {
    around(role, level, log, now, false, 0)
}

fn around(
    role: NpcRole,
    level: u32,
    log: &QuestLog,
    now: GameTime,
    window_open: bool,
    affinity: u32,
) -> Vec<&'static QuestTemplate> {
    let mut record = NpcAffinity::new("class_instructor");
    record.value = affinity;
    let records = [record];
    let conditions = Conditions {
        level,
        log,
        now,
        window_open,
        affinity: &records,
    };
    eligible(&captain(), role, &conditions)
}

#[test]
fn each_offer_states_its_own_numbers_and_hidden_rewards_are_not_in_the_text() {
    assert_eq!(TEMPLATES.len(), 9);
    for template in &TEMPLATES {
        assert!(template.offer.contains(&template.goal.to_string()) || template.goal == 1);
        assert!(
            template.offer.contains(&template.reward_gold.to_string()) || template.reward_gold == 0
        );
        assert!(offer_text_ok(template, template.offer));
        // 숨은 점수는 문구 어디에도 없고, 숨은 보상이 있는 의뢰는 호감도 해금(단계)에 묶여 있다.
        if template.reward_hidden > 0 {
            assert!(template.unlock.is_some(), "{}", template.id);
        }
        assert!(!template.offer.contains("숨은") && !template.title.contains("숨은"));
    }
    let ids: Vec<_> = TEMPLATES.iter().map(|template| template.id).collect();
    for id in [
        "heidel_posture",
        "heidel_patrol",
        "heidel_trial",
        "farm_errand",
        "rat_cull",
        "drill_assist",
    ] {
        assert!(ids.contains(&id), "{id}");
    }
}

#[test]
fn only_templates_for_the_role_and_level_are_offered_in_table_order() {
    let log = QuestLog::default();
    let now = GameTime(0);
    assert_eq!(ids(plain(NpcRole::Watch, 1, &log, now)), ["patrol_beasts"]);
    assert_eq!(
        ids(plain(NpcRole::Watch, 3, &log, now)),
        ["patrol_beasts", "clear_dungeon"]
    );
    assert_eq!(
        ids(plain(NpcRole::Innkeeper, 1, &log, now)),
        ["errand_post"]
    );
    assert!(plain(NpcRole::ClassInstructor, 9, &log, now).is_empty());
}

#[test]
fn an_active_quest_a_finished_template_and_a_cooldown_each_stop_the_offer() {
    let now = GameTime(0);
    let mut log = QuestLog::default();
    log.done.push("patrol_beasts".into());
    assert!(plain(NpcRole::Watch, 1, &log, now).is_empty());
    let mut busy = QuestLog::default();
    busy.accept("errand_post", &NpcId::new("gate_innkeeper"), 1);
    assert!(plain(NpcRole::Watch, 5, &busy, now).is_empty());
    let mut cooling = QuestLog::default();
    cooling.cool_down(&captain(), GameTime(COOLDOWN_SECONDS));
    assert!(plain(NpcRole::Watch, 5, &cooling, now).is_empty());
    assert!(!plain(NpcRole::Watch, 5, &cooling, GameTime(COOLDOWN_SECONDS)).is_empty());
}

#[test]
fn hidden_errands_open_by_affinity_in_order_and_stay_open_without_the_window() {
    let (log, now) = (QuestLog::default(), GameTime(0));
    let heidel = |window, affinity, log: &QuestLog| {
        ids(around(
            NpcRole::ClassInstructor,
            5,
            log,
            now,
            window,
            affinity,
        ))
    };
    assert!(heidel(false, 19, &log).is_empty(), "해금 전에는 없다");
    assert_eq!(heidel(false, 20, &log), ["heidel_posture"]);
    // 창이 닫혀도 이미 해금한 숨은 의뢰는 나온다. 아르바이트는 창이 있어야 함께 나온다.
    assert_eq!(heidel(true, 20, &log), ["heidel_posture", "drill_assist"]);
    // 50·80 이어도 앞 단계를 끝내지 않으면 열리지 않는다.
    assert_eq!(heidel(false, 90, &log), ["heidel_posture"]);
    let mut first = QuestLog::default();
    first.done.push("heidel_posture".into());
    assert_eq!(heidel(false, 50, &first), ["heidel_patrol"]);
    assert!(heidel(false, 49, &first).is_empty());
    first.done.push("heidel_patrol".into());
    // 졸업 시험은 레벨 2 부터다 (폐광 권장 레벨).
    assert_eq!(heidel(false, 80, &first), ["heidel_trial"]);
    let low = ids(around(NpcRole::ClassInstructor, 1, &first, now, false, 80));
    assert!(low.is_empty());
    first.done.push("heidel_trial".into());
    assert!(heidel(false, 100, &first).is_empty());
}

#[test]
fn part_time_jobs_need_the_window_repeat_and_stop_at_three_jobs_or_36_gold_a_day() {
    let now = GameTime(10 * SECONDS_PER_DAY + 5);
    let mut log = QuestLog::default();
    assert!(
        around(NpcRole::Watch, 1, &log, now, false, 0)
            .iter()
            .all(|t| t.id != "rat_cull")
    );
    let open = |log: &QuestLog| ids(around(NpcRole::Watch, 1, log, now, true, 0));
    assert_eq!(open(&log), ["patrol_beasts", "rat_cull"]);
    // 끝내도 완료 목록에 들어가지 않아 다시 나온다 (장부에만 적힌다).
    log.record_part_time(day_of(now), 15);
    log.record_part_time(day_of(now), 15);
    assert!(open(&log).contains(&"rat_cull"));
    log.record_part_time(day_of(now), 6);
    assert!(!open(&log).contains(&"rat_cull"), "하루 3건");
    // 다음 날은 장부가 새로 시작한다.
    let tomorrow = GameTime(11 * SECONDS_PER_DAY);
    let next = around(NpcRole::Watch, 1, &log, tomorrow, true, 0);
    assert!(ids(next).contains(&"rat_cull"));
    // 36골드 상한: 마지막 건은 남은 몫만큼만 받는다.
    let mut gold = QuestLog::default();
    gold.record_part_time(day_of(now), 15);
    gold.record_part_time(day_of(now), 15);
    assert_eq!(part_time_gold(&gold, now, 15), 6);
    gold.record_part_time(day_of(now), 6);
    assert_eq!(part_time_gold(&gold, now, 15), 0);
    assert_eq!(part_time_gold(&gold, tomorrow, 15), 15);
    assert!(
        !around(NpcRole::Watch, 1, &gold, now, true, 0)
            .iter()
            .any(|t| t.part_time)
    );
}

#[test]
fn the_part_time_table_adds_up_to_the_designed_numbers() {
    let jobs: Vec<_> = TEMPLATES.iter().filter(|t| t.part_time).collect();
    let gold: Vec<_> = jobs.iter().map(|t| (t.id, t.reward_gold)).collect();
    assert_eq!(
        gold,
        [("farm_errand", 12), ("rat_cull", 15), ("drill_assist", 10)]
    );
    assert_eq!((PART_TIME_DAILY_JOBS, PART_TIME_DAILY_GOLD), (3, 36));
    assert_eq!(
        jobs.iter().filter(|t| t.grants_affinity).count(),
        1,
        "호감도는 훈련장 보조만 준다"
    );
    // 숨은 점수 보상 합: 단계 상한 40 안에 든다.
    let hidden: u32 = TEMPLATES.iter().map(|t| t.reward_hidden).sum();
    assert_eq!(hidden, 2 + 3 + 5);
}

#[test]
fn events_count_only_for_the_matching_kind_and_place() {
    assert!(counts(QuestKind::WinBattles, QuestEvent::BattleWon));
    assert!(!counts(
        QuestKind::WinBattles,
        QuestEvent::DungeonCleared("abandoned_mine")
    ));
    assert!(counts(
        QuestKind::ReachPlace("merchant_post"),
        QuestEvent::Arrived("merchant_post")
    ));
    assert!(!counts(
        QuestKind::ReachPlace("merchant_post"),
        QuestEvent::Arrived("gate")
    ));
    assert!(counts(
        QuestKind::ClearDungeon,
        QuestEvent::DungeonCleared("anywhere")
    ));
    assert!(counts(
        QuestKind::ClearDungeonAt("abandoned_mine"),
        QuestEvent::DungeonCleared("abandoned_mine")
    ));
    assert!(!counts(
        QuestKind::ClearDungeonAt("abandoned_mine"),
        QuestEvent::DungeonCleared("graveyard")
    ));
    assert!(counts(QuestKind::DummyHits, QuestEvent::DummyHit));
    assert!(!counts(QuestKind::DummyHits, QuestEvent::BattleWon));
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
    // 새 템플릿도 같은 규칙: 템플릿에 없는 숫자는 거절한다.
    let drill = super::template("drill_assist").unwrap();
    assert!(offer_text_ok(drill, "허수아비를 200번 치면 10골드다."));
    assert!(!offer_text_ok(drill, "허수아비를 500번 치면 10골드다."));
}
