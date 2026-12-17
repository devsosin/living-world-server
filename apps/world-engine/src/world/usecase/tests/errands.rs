//! 하이델의 숨은 의뢰 3단과 아르바이트 3종 (design/35 §3, SRV-424): 해금·연쇄·창·하루 한도·보상, 숨은 보상 비노출.

use living_world_domain::character::{HiddenProgress, SECONDS_PER_DAY};
use living_world_domain::ids::{ItemId, LocationId, NpcId};
use living_world_domain::npc::{NpcAffinity, NpcDef};
use living_world_domain::stats::StatId;
use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{EventBody, EventSeq, ItemSource};

use super::fixture::fixture;
use crate::world::repository::{ClientSignal, builtin_state};
use crate::world::types::WorldState;
use crate::world::usecase::activity::{Activity, apply};
use crate::world::usecase::quest::{self, Trigger};

const HEIDEL: &str = "class_instructor";
const DAY: u64 = SECONDS_PER_DAY;

fn state_at(level: u32, affinity: u32, day: u64) -> WorldState {
    let mut state = builtin_state().unwrap();
    state.character.level = level;
    state.character.position = Position::AtNode {
        location: LocationId::new("gate"),
    };
    state.activity_time = GameTime(day * DAY + 100);
    let mut record = NpcAffinity::new(HEIDEL);
    record.value = affinity;
    state.character.affinity.push(record);
    state
}

fn npc(state: &WorldState, id: &str) -> NpcDef {
    state.catalog.npc(&NpcId::new(id)).cloned().unwrap()
}

fn offered(state: &WorldState, id: &str) -> Option<&'static str> {
    let now = state.activity_time;
    quest::offer(state, &npc(state, id), now).map(|offer| offer.template.id)
}

fn take(state: &mut WorldState, id: &str, template: &str) {
    let now = state.activity_time;
    let def = npc(state, id);
    quest::accept(state, &def, template, now).unwrap();
}

fn hits(state: &mut WorldState, count: u32) {
    for _ in 0..count {
        apply(state, Activity::DummyStrike { weapon: None });
    }
}

fn wins(state: &mut WorldState, count: u32) {
    for _ in 0..count {
        quest::observe(state, Some(Trigger::BattleWon));
    }
}

fn hidden(state: &WorldState) -> u32 {
    state.character.hidden_points("kingdom")
}

fn events(state: &WorldState) -> Vec<EventBody> {
    state
        .events
        .since(EventSeq(0))
        .into_iter()
        .map(|event| event.body)
        .collect()
}

#[test]
fn a_hidden_errand_is_not_offered_before_its_affinity_and_opens_at_twenty() {
    // 창이 닫힌 레벨이라 아르바이트는 없고 숨은 의뢰만 남는다.
    let state = state_at(21, 19, 3);
    assert!(!quest::ask_available(
        &state,
        &npc(&state, HEIDEL),
        state.activity_time
    ));
    assert_eq!(offered(&state, HEIDEL), None);
    let state = state_at(21, 20, 3);
    assert!(quest::ask_available(
        &state,
        &npc(&state, HEIDEL),
        state.activity_time
    ));
    assert_eq!(offered(&state, HEIDEL), Some("heidel_posture"));
}

#[test]
fn the_three_steps_finish_in_order_with_their_table_rewards_and_no_visible_hidden_numbers() {
    let mut state = state_at(5, 90, 3);
    // 호감도가 높아도 앞 단계가 먼저다.
    assert_eq!(offered(&state, HEIDEL), Some("heidel_posture"));
    take(&mut state, HEIDEL, "heidel_posture");
    let gold = state.character.gold;
    hits(&mut state, 199);
    assert!(state.character.quests.active[0].progress == 199);
    hits(&mut state, 1);
    assert_eq!(state.character.gold, gold + 20);
    assert_eq!(
        hidden(&state),
        2 + 8,
        "200타 = 숨은 점수 8점(25타 1점) + 보상 2점"
    );
    assert!(state.character.quests.is_done("heidel_posture"));
    // 2단: 전투 승리 5번 → 갑옷 한 벌(가방), 숨은 점수 +3.
    assert_eq!(offered(&state, HEIDEL), Some("heidel_patrol"));
    take(&mut state, HEIDEL, "heidel_patrol");
    let before = hidden(&state);
    wins(&mut state, 4);
    assert!(!state.character.quests.is_done("heidel_patrol"));
    wins(&mut state, 1);
    assert_eq!(hidden(&state), before + 3);
    assert_eq!(
        state
            .character
            .inventory
            .count(&ItemId::new("leather_armor")),
        1,
        "표의 장비가 가방에 들어갔다"
    );
    // 3단: 폐광 정복(다른 던전은 세지 않는다) → 골드 100, 물약 3, 숨은 점수 +5.
    assert_eq!(offered(&state, HEIDEL), Some("heidel_trial"));
    take(&mut state, HEIDEL, "heidel_trial");
    quest::observe(
        &mut state,
        Some(Trigger::DungeonCleared("graveyard".into())),
    );
    assert!(!state.character.quests.is_done("heidel_trial"));
    let (gold, before) = (state.character.gold, hidden(&state));
    quest::observe(
        &mut state,
        Some(Trigger::DungeonCleared("abandoned_mine".into())),
    );
    assert_eq!(state.character.gold, gold + 100);
    assert_eq!(hidden(&state), before + 5);
    assert_eq!(
        offered(&state, HEIDEL),
        Some("drill_assist"),
        "연쇄가 끝나면 아르바이트만 남는다"
    );
    // 이벤트에는 숨은 점수도 호감도도 없다. 보상 아이템과 문구만 있다.
    let all = events(&state);
    let json = serde_json::to_string(&all).unwrap();
    assert!(!json.contains("hidden") && !json.contains("affinity"));
    assert!(all.iter().any(|body| matches!(
        body,
        EventBody::ItemGained {
            source: ItemSource::Quest,
            ..
        }
    )));
    let done: Vec<_> = all
        .iter()
        .filter_map(|body| match body {
            EventBody::QuestCompleted { quest_id, .. } => Some(quest_id.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(done, ["heidel_posture", "heidel_patrol", "heidel_trial"]);
}

#[test]
fn hidden_rewards_stop_at_the_stage_cap() {
    let mut state = state_at(5, 90, 3);
    state.character.hidden.push(HiddenProgress {
        stage: "kingdom".into(),
        stat: StatId::Str,
        points: 39,
        hits: 0,
        day: 0,
        day_points: 0,
    });
    state.character.quests.done.push("heidel_posture".into());
    take(&mut state, HEIDEL, "heidel_patrol");
    wins(&mut state, 5);
    assert_eq!(hidden(&state), 40);
}

#[test]
fn an_unlocked_errand_can_be_finished_after_the_window_closes() {
    let mut state = state_at(20, 30, 3);
    take(&mut state, HEIDEL, "heidel_posture");
    hits(&mut state, 100);
    state.character.level = 21;
    hits(&mut state, 100);
    assert!(state.character.quests.is_done("heidel_posture"));
    // 창이 닫혔으니 숨은 점수 타격은 오르지 않았다: 20레벨에서 쳤던 100타(4점)와 보상 2점뿐이다.
    assert_eq!(hidden(&state), 4 + 2);
}

#[tokio::test]
async fn dummy_hits_count_only_while_connected() {
    let mut state = state_at(5, 0, 3);
    take(&mut state, HEIDEL, "drill_assist");
    let clock = fixture().clock;
    state.signal = ClientSignal::tracked(clock);
    hits(&mut state, 300);
    assert_eq!(state.character.quests.active[0].progress, 0);
    state.signal.touch();
    hits(&mut state, 5);
    assert_eq!(state.character.quests.active[0].progress, 5);
}

#[tokio::test]
async fn part_time_jobs_pay_the_table_gold_up_to_three_jobs_and_36_gold_a_day() {
    let mut state = state_at(2, 0, 7);
    let gold = state.character.gold;
    // 1: 쥐잡이 15 → 2: 쥐잡이 15 → 3: 쥐잡이 15 인데 남은 몫 6 만 받는다.
    for expect in [15, 15, 6] {
        let before = state.character.gold;
        assert_eq!(offered(&state, "gate_captain"), Some("patrol_beasts"));
        state.character.quests.done.push("patrol_beasts".into());
        assert_eq!(offered(&state, "gate_captain"), Some("rat_cull"));
        take(&mut state, "gate_captain", "rat_cull");
        wins(&mut state, 2);
        assert_eq!(state.character.gold, before + expect);
        assert!(
            !state.character.quests.is_done("rat_cull"),
            "반복할 수 있다"
        );
        state
            .character
            .quests
            .done
            .retain(|id| id != "patrol_beasts");
    }
    assert_eq!(state.character.gold, gold + 36);
    // 오늘은 더 없다. 다음 날에는 다시 열린다.
    state.character.quests.done.push("patrol_beasts".into());
    assert_eq!(offered(&state, "gate_captain"), None);
    state.activity_time = GameTime(8 * DAY + 100);
    assert_eq!(offered(&state, "gate_captain"), Some("rat_cull"));
}

#[test]
fn part_time_jobs_vanish_when_the_window_closes_and_drill_assist_raises_the_bond() {
    let mut closed = state_at(21, 0, 7);
    closed.character.quests.done.push("patrol_beasts".into());
    closed.character.quests.done.push("clear_dungeon".into());
    assert_eq!(offered(&closed, "gate_captain"), None);
    assert_eq!(offered(&closed, HEIDEL), None);
    let mut state = state_at(5, 0, 7);
    assert_eq!(offered(&state, HEIDEL), Some("drill_assist"));
    take(&mut state, HEIDEL, "drill_assist");
    let gold = state.character.gold;
    hits(&mut state, 200);
    assert_eq!(state.character.gold, gold + 10);
    // 200타가 만든 호감도(타격 50타마다 +1, 하루 3까지) + 훈련장 보조 +5.
    assert_eq!(state.character.affinity[0].value, 3 + 5);
    // 훈련장 보조는 반복할 수 있다.
    assert_eq!(offered(&state, HEIDEL), Some("drill_assist"));
}

#[test]
fn the_farm_errand_pays_twelve_once_per_trip() {
    let mut state = state_at(5, 0, 7);
    state.character.quests.done.push("errand_post".into());
    assert_eq!(offered(&state, "gate_innkeeper"), Some("farm_errand"));
    take(&mut state, "gate_innkeeper", "farm_errand");
    let gold = state.character.gold;
    quest::observe(&mut state, Some(Trigger::Arrived("arden_farm".into())));
    assert_eq!(state.character.gold, gold + 12);
    assert_eq!(offered(&state, "gate_innkeeper"), Some("farm_errand"));
}
