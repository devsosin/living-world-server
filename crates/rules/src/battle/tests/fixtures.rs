//! 전투 테스트 공용 조립 함수.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::unit::Tactic;

use crate::battle::*;
use crate::capture::TameProfile;
use crate::random::{RandomSource, SeededRandom};

pub(super) fn stats(max_hp: u32, attack: u32, accuracy: u32) -> Attributes {
    Attributes {
        max_hp,
        max_mp: 30,
        attack,
        defense: 2,
        accuracy,
        evasion: 0,
    }
}

pub(super) fn participant(id: u64, side: Side, player: bool, s: Attributes) -> BattleParticipant {
    BattleParticipant {
        id: EntityId(id),
        side,
        is_player_character: player,
        stats: s,
        hp: s.max_hp,
        mp: s.max_mp,
        tactic: Tactic::default(),
        tame: None,
        taming_skill: 0,
        bounty: Bounty::default(),
    }
}

pub(super) fn duel(player: Attributes, enemy: Attributes) -> Vec<BattleParticipant> {
    vec![
        participant(1, Side::Allied, true, player),
        participant(2, Side::Hostile, false, enemy),
    ]
}

pub(super) fn run(setup: BattleSetup) -> (BattleState, Vec<TickResult>) {
    replay(setup, &[]).unwrap()
}

/// 포획 가능 종의 기본 프로필 (기본률 0.3, 저항 0).
pub(super) fn tameable() -> TameProfile {
    TameProfile {
        species: None,
        base_rate: 0.3,
        resistance: 0.0,
    }
}

/// 첫 난수가 `chance` 미만이면(성공) / 이상이면(실패) 나오는 시드. 테이밍은 첫 틱 첫 난수를 쓴다.
pub(super) fn seed_for(chance: f64, success: bool) -> u64 {
    (0..10_000)
        .find(|&seed| (SeededRandom::new(seed).next_unit() < chance) == success)
        .unwrap()
}

/// 시작한 전투를 끝까지 진행한다 (명령 없음). 유닛 상태를 미리 바꿔 둔 전투를 돌릴 때 쓴다.
pub(super) fn run_state(mut state: BattleState) -> (BattleState, Vec<TickResult>) {
    let mut ticks = Vec::new();
    while !state.is_finished() {
        ticks.push(step(&mut state, &[]).unwrap());
    }
    (state, ticks)
}

/// 시작한 전투에서 `id` 유닛이 이미 도주 중인 상태로 만든다.
pub(super) fn start_fleeing(setup: BattleSetup, id: u64) -> BattleState {
    let mut state = start_battle(setup).unwrap();
    let unit = state
        .units
        .iter_mut()
        .find(|u| u.id == EntityId(id))
        .unwrap();
    unit.fleeing = true;
    state
}
