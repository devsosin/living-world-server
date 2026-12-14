//! 전투 설정: 플레이어 캐릭터·준비된 부대 유닛·조우 상대를 참가자로 만들고 종료 훅을 붙인다.

use living_world_domain::character::Character;
use living_world_domain::monster::MonsterSpecies;
use living_world_domain::unit::{Tactic, Unit, UnitStatus};
use living_world_protocol::Encounter;
use living_world_rules::battle::{BattleId, BattleParticipant, BattleSetup, Bounty, Side};
use living_world_rules::capture::TameProfile;
use living_world_rules::random::RandomSource;

use super::super::outcome;
use crate::battle::StartBattle;
use crate::world::types::WorldState;

/// 난수 한 번으로 전투 시드를 만들 때의 비트 수 (`f64` 가슴 정밀도).
const SEED_BITS: u32 = 53;

/// 조우를 전투 시작 요청으로 만든다. 조우가 없거나 이미 전투 중이면 `None` (잠금도 푼다).
pub(in crate::world::usecase) fn prepare(state: &mut WorldState) -> Option<StartBattle> {
    let request = build(state);
    if request.is_none() {
        state.engaging = false;
    }
    request
}

fn build(state: &mut WorldState) -> Option<StartBattle> {
    if state.battle.is_some() {
        return None;
    }
    let encounter = state.encounter.as_ref()?;
    state.catalog.species(&encounter.species)?;
    state.last_battle += 1;
    let seed = (state.rng.next_unit() * (1u64 << SEED_BITS) as f64) as u64;
    state.battle_seed = Some(seed);
    let setup = setup_for(state, BattleId(state.last_battle), seed)?;
    Some(StartBattle::new(setup).on_end(Box::new(outcome::apply)))
}

/// 재시작으로 끊긴 전투의 설정을 저장된 ID·시드와 (전투 중 멈춰 있던) 월드 상태에서 다시 만든다.
pub(in crate::world::usecase) fn rebuild(state: &WorldState) -> Option<BattleSetup> {
    setup_for(state, BattleId(state.battle?.0), state.battle_seed?)
}

fn setup_for(state: &WorldState, id: BattleId, seed: u64) -> Option<BattleSetup> {
    let encounter = state.encounter.as_ref()?;
    let species = state.catalog.species(&encounter.species)?;
    let mut participants = vec![player(state)];
    participants.extend(
        state
            .army
            .units()
            .iter()
            .filter(|unit| unit.status == UnitStatus::Ready && unit.hp > 0)
            .map(|unit| ally(unit, state)),
    );
    participants.push(foe(encounter, species));
    Some(BattleSetup::new(id, seed, participants))
}

fn player(state: &WorldState) -> BattleParticipant {
    let character: &Character = &state.character;
    BattleParticipant {
        id: character.id,
        side: Side::Allied,
        is_player_character: true,
        stats: character.stats,
        hp: character.hp,
        mp: character.mp,
        tactic: state.tactic,
        tame: None,
        taming_skill: character.taming,
        bounty: Bounty::default(),
    }
}

fn ally(unit: &Unit, state: &WorldState) -> BattleParticipant {
    BattleParticipant {
        id: unit.id,
        side: Side::Allied,
        is_player_character: false,
        stats: unit.stats,
        hp: unit.hp,
        mp: unit.stats.max_mp,
        tactic: state.tactic,
        tame: None,
        taming_skill: 0,
        bounty: Bounty::default(),
    }
}

fn foe(encounter: &Encounter, species: &MonsterSpecies) -> BattleParticipant {
    BattleParticipant {
        id: encounter.id,
        side: Side::Hostile,
        is_player_character: false,
        stats: species.stats,
        hp: species.stats.max_hp,
        mp: species.stats.max_mp,
        tactic: Tactic::default(),
        tame: TameProfile::from_species(species),
        taming_skill: 0,
        bounty: Bounty {
            experience: u32::try_from(species.exp_reward).unwrap_or(u32::MAX),
            gold: species.gold_reward,
            drops: Vec::new(),
        },
    }
}
