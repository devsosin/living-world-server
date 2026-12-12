//! 시작 상태: 정적 월드 데이터에서 만든다.

use living_world_domain::unit::{PendingTamed, Tactic};
use living_world_domain::world::{StaticWorld, WorldError, static_world};
use living_world_protocol::StateVersion;
use living_world_rules::random::SeededRandom;

use super::catalog::Catalog;
use super::events::EventLog;
use super::idempotency::IdempotencyLog;
use super::jobs::JobQueue;
use crate::world::constants::{INITIAL_ENTITY_ID, INITIAL_STATE_VERSION, RNG_SEED};
use crate::world::types::WorldState;

/// 정적 월드 한 벌에서 새 월드 상태를 만든다 (복제·변형한 월드도 같은 길로 시작한다).
pub fn initial_state(world: StaticWorld) -> WorldState {
    WorldState {
        map: world.map,
        character: world.character,
        army: world.army,
        pending: PendingTamed::empty(),
        tactic: Tactic::default(),
        state_version: StateVersion(INITIAL_STATE_VERSION),
        last_job: 0,
        events: EventLog::new(),
        idempotency: IdempotencyLog::new(),
        jobs: JobQueue::new(),
        travel: None,
        encounter: None,
        battle: None,
        rng: SeededRandom::new(RNG_SEED),
        catalog: Catalog {
            species: world.species,
            tables: world.encounter_tables,
        },
        last_entity: INITIAL_ENTITY_ID,
    }
}

/// 내장 정적 월드의 시작 상태.
///
/// # Errors
/// 내장 데이터가 깨졌을 때 `WorldError`.
pub fn builtin_state() -> Result<WorldState, WorldError> {
    static_world().map(initial_state)
}
