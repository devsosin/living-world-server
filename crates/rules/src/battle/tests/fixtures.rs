//! 전투 테스트 공용 조립 함수.

use living_world_domain::EntityId;
use living_world_domain::stats::Stats;
use living_world_domain::unit::Tactic;

use crate::battle::*;

pub(super) fn stats(max_hp: u32, attack: u32, accuracy: u32) -> Stats {
    Stats {
        max_hp,
        max_mp: 30,
        attack,
        defense: 2,
        accuracy,
        evasion: 0,
    }
}

pub(super) fn participant(id: u64, side: Side, player: bool, s: Stats) -> BattleParticipant {
    BattleParticipant {
        id: EntityId(id),
        side,
        is_player_character: player,
        stats: s,
        hp: s.max_hp,
        mp: s.max_mp,
        tactic: Tactic::default(),
        tameable: false,
        bounty: Bounty::default(),
    }
}

pub(super) fn duel(player: Stats, enemy: Stats) -> Vec<BattleParticipant> {
    vec![
        participant(1, Side::Allied, true, player),
        participant(2, Side::Hostile, false, enemy),
    ]
}

pub(super) fn run(setup: BattleSetup) -> (BattleState, Vec<TickResult>) {
    replay(setup, &[]).unwrap()
}
