//! 무인 시나리오의 재시작 (SRV-42): 오크 분쟁 도중에 저장했다 되살려도 끊기지 않은 월드와 같은 길을 간다.

use living_world_domain::time::GameTime;
use living_world_protocol::EventSeq;

use super::super::doc::capture;
use super::restore;
use crate::clock::ClockReading;
use crate::world::faction::TICK_SECONDS;
use crate::world::repository::builtin_state;
use crate::world::types::WorldState;
use crate::world::usecase::settle::settle_due;

const START: u64 = 63_189_600;

fn run_until(state: &mut WorldState, from_tick: u64, to_tick: u64) {
    for n in from_tick..=to_tick {
        settle_due(state, GameTime(START + n * TICK_SECONDS));
    }
}

#[test]
fn a_restart_in_the_middle_of_the_orc_conflict_changes_nothing() {
    let mut straight = builtin_state().unwrap();
    run_until(&mut straight, 1, 40);

    // 틱 10(식량난 사건 진행 중)에서 한 번, 틱 20(국경전 진행 중)에서 한 번 저장했다 되살린다.
    let mut resumed = builtin_state().unwrap();
    run_until(&mut resumed, 1, 10);
    for (from, to) in [(11, 20), (21, 40)] {
        let now = ClockReading {
            game_time: GameTime(START + (from - 1) * TICK_SECONDS),
            time_scale: 6.0,
            server_time_ms: 0,
        };
        let saved = capture(&resumed, now).unwrap();
        let events = resumed.events.since(EventSeq(0));
        resumed = restore(builtin_state().unwrap(), &saved, events).unwrap();
        run_until(&mut resumed, from, to);
    }

    assert_eq!(resumed.politics.factions, straight.politics.factions);
    assert_eq!(resumed.politics.territories, straight.politics.territories);
    assert_eq!(resumed.politics.events, straight.politics.events);
    assert_eq!(
        resumed.events.since(EventSeq(0)),
        straight.events.since(EventSeq(0))
    );
}
