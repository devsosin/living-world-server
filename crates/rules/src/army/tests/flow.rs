//! 포획 → 편입 흐름을 `rules` 함수 조합만으로 재현한다.

use living_world_domain::EntityId;
use living_world_domain::unit::{Army, PendingTamed, Tactic};

use super::fixtures::*;
use crate::army::{replace_with_pending, settle_tamed};
use crate::battle::{
    BattleCommand, BattleId, BattleParticipant, BattleSetup, BattleState, Bounty, Side, Vec2,
    start_battle, step,
};
use crate::capture::{TameLedger, TameProfile, capture_chance};
use crate::random::{RandomSource, SeededRandom};

fn participant(id: u64, side: Side, player: bool, tame: Option<TameProfile>) -> BattleParticipant {
    BattleParticipant {
        id: EntityId(id),
        side,
        is_player_character: player,
        stats: stats(30),
        hp: 30,
        mp: 0,
        tactic: Tactic::default(),
        tame,
        taming_skill: 2,
        bounty: Bounty::default(),
    }
}

/// 테이밍에 성공하는 전투를 돌려 포획 개체 `foe` 를 만든다.
fn tame_in_battle(foe: u64) -> BattleState {
    let profile = TameProfile {
        species: Some(wolf().id),
        base_rate: 0.3,
        resistance: 0.0,
    };
    let chance = capture_chance(&profile, 1.0, 2);
    let seed = (0..10_000)
        .find(|&s| SeededRandom::new(s).next_unit() < chance)
        .unwrap();
    let players = vec![
        participant(1, Side::Allied, true, None),
        participant(foe, Side::Hostile, false, Some(profile.clone())),
        participant(foe + 100, Side::Hostile, false, None),
    ];
    let mut state = start_battle(BattleSetup::new(BattleId(1), seed, players)).unwrap();
    let at = state.units[0].position;
    state.units[1].position = Vec2::new(at.x + 1.5, at.y);
    step(
        &mut state,
        &[(
            1,
            BattleCommand::Tame {
                target: EntityId(foe),
            },
        )],
    )
    .unwrap();
    state
}

#[test]
fn tame_then_enlist_into_empty_army() {
    let state = tame_in_battle(2);
    assert_eq!(state.tamed().len(), 1);
    let s = settle_tamed(
        &Army::empty(),
        &PendingTamed::empty(),
        state.tamed(),
        &[wolf()],
        &[],
        &mut TameLedger::default(),
    );
    assert_eq!(s.enlisted, vec![EntityId(2)]);
    assert_eq!(s.army.units()[0].id, EntityId(2));
}

#[test]
fn tame_with_full_army_holds_then_replace_resolves() {
    let state = tame_in_battle(50);
    let s = settle_tamed(
        &army_of(8),
        &PendingTamed::empty(),
        state.tamed(),
        &[wolf()],
        &[],
        &mut TameLedger::default(),
    );
    assert_eq!(
        (s.held.clone(), s.army.used_slots()),
        (vec![EntityId(50)], 8)
    );
    let (army, rest, released) =
        replace_with_pending(&s.army, &s.pending, EntityId(50), EntityId(1)).unwrap();
    assert!(army.contains(EntityId(50)) && rest.is_empty());
    assert_eq!(released.id, EntityId(1));
}
