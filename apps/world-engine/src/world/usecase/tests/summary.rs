//! 자리를 비운 동안 요약 (D-019): 중요한 것만, 상한 5, 중요도순, 같은 입력이면 같은 결과.

use living_world_domain::ids::LocationId;
use living_world_domain::time::GameTime;
use living_world_protocol::{
    BattleEndInfo, BattleId, BattleResult, CatchUp, CatchUpReason, EventBody, EventSeq,
    HighlightKind, WorldEvent,
};

use crate::world::repository::builtin_state;
use crate::world::types::WorldState;
use crate::world::usecase::summary::{mark as away_mark, summarize};

const START: GameTime = GameTime(1_000);
const LATER: GameTime = GameTime(1_000 + 7_200);

fn add(state: &mut WorldState, text: &str, body: EventBody) {
    state.events.append(state.state_version, text.into(), body);
}

fn arrived(state: &mut WorldState, place: &str) {
    add(
        state,
        &format!("{place}에 도착했다."),
        EventBody::MoveCompleted {
            location: Some(LocationId::new(place)),
            point: None,
        },
    );
}

fn battle(state: &mut WorldState, result: BattleResult) {
    add(
        state,
        "전투가 끝났다.",
        EventBody::BattleEnded(BattleEndInfo {
            battle_id: BattleId(1),
            tick: 30,
            result,
            tamed: Vec::new(),
            unit_records: Vec::new(),
            place: None,
            replay_available: false,
            party: None,
        }),
    );
}

fn victory() -> BattleResult {
    BattleResult::Victory {
        experience: 10,
        boss_experience: 0,
        gold: 5,
        drops: Vec::new(),
    }
}

fn summary(state: &WorldState) -> Option<(WorldEvent, CatchUp)> {
    let event = state.events.since(EventSeq(0)).into_iter().last()?;
    match event.body.clone() {
        EventBody::CatchUpCompleted(summary) => Some((event, summary)),
        _ => None,
    }
}

#[test]
fn highlights_are_ranked_by_importance_and_cap_at_five_with_the_rest_counted() {
    let mut state = builtin_state().unwrap();
    let from = away_mark(&state, START);
    arrived(&mut state, "gate");
    battle(&mut state, victory());
    battle(
        &mut state,
        BattleResult::Defeat {
            hp_recovery_ratio: 0.5,
            experience_loss_ratio: 0.1,
            injured_units: Vec::new(),
        },
    );
    battle(&mut state, BattleResult::Draw);
    battle(&mut state, BattleResult::Fled);
    arrived(&mut state, "north_forest");
    state.character.level += 1;
    assert!(summarize(&mut state, from, CatchUpReason::Restart, LATER));
    let (event, summary) = summary(&state).unwrap();
    assert_eq!(summary.away_game_seconds, 7_200);
    assert_eq!(summary.from_seq, EventSeq(from.seq.0 + 1));
    let kinds: Vec<_> = summary.highlights.iter().map(|h| h.kind).collect();
    assert_eq!(
        kinds,
        vec![
            HighlightKind::LevelUp,
            HighlightKind::BattleLost,
            HighlightKind::BattleWon,
            HighlightKind::BattleFled,
            HighlightKind::Arrived,
        ]
    );
    // 도착은 마지막 하나만, 무승부는 상한에 밀려 센다.
    assert_eq!(summary.highlights[4].text, "north_forest에 도착했다.");
    assert_eq!(summary.omitted, 1);
    assert!(event.text.contains("2시간"));
}

#[test]
fn it_does_not_bump_state_version_and_skips_quiet_stretches() {
    let mut state = builtin_state().unwrap();
    let from = away_mark(&state, START);
    let version = state.state_version;
    assert!(!summarize(&mut state, from, CatchUpReason::Restart, LATER));
    assert!(summary(&state).is_none());
    arrived(&mut state, "gate");
    assert!(summarize(&mut state, from, CatchUpReason::Reconnect, LATER));
    assert_eq!(state.state_version, version);
}

#[test]
fn the_same_events_give_the_same_summary() {
    let build = || {
        let mut state = builtin_state().unwrap();
        let from = away_mark(&state, START);
        arrived(&mut state, "gate");
        battle(&mut state, victory());
        summarize(&mut state, from, CatchUpReason::Restart, LATER);
        summary(&state).unwrap().1
    };
    assert_eq!(build(), build());
}
