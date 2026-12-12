//! 월드 한 개의 메모리 상태. 월드 액터(`WorldStore`)만 가진다.

use living_world_domain::character::Character;
use living_world_domain::map::GameMap;
use living_world_domain::unit::{Army, PendingTamed, Tactic};
use living_world_protocol::StateVersion;

use super::repository::{EventLog, IdempotencyLog};

/// 확정 상태와 그 기록. 바꾸는 길은 액터에 보낸 명령 하나뿐이다.
#[derive(Debug)]
pub struct WorldState {
    pub map: GameMap,
    pub character: Character,
    pub army: Army,
    pub pending: PendingTamed,
    pub tactic: Tactic,
    pub state_version: StateVersion,
    /// 마지막으로 발급한 행동 작업 번호.
    pub last_job: u64,
    pub events: EventLog,
    pub idempotency: IdempotencyLog,
}
