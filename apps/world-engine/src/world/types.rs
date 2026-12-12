//! 월드 한 개의 메모리 상태. 월드 액터(`WorldStore`)만 가진다.

use living_world_domain::character::Character;
use living_world_domain::map::GameMap;
use living_world_domain::unit::{Army, PendingTamed, Tactic};
use living_world_protocol::{Encounter, StateVersion};
use living_world_rules::random::SeededRandom;

use super::repository::{Catalog, EventLog, IdempotencyLog, JobQueue};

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
    /// 완료 예정 작업 (이동 도착).
    pub jobs: JobQueue,
    /// 도착에서 맞닥뜨린 상대. 다음 이동을 시작하면 사라진다 (전투 연결은 server#13).
    pub encounter: Option<Encounter>,
    /// 조우 판정·종 선택용 난수원 (서버 하나, 시드 고정).
    pub rng: SeededRandom,
    pub catalog: Catalog,
    /// 마지막으로 발급한 조우 상대 개체 번호.
    pub last_entity: u64,
}
