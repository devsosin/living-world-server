//! 월드 상태 ↔ 저장 문서. 정적 데이터(지도·카탈로그·배회 개체 정의)는 담지 않고 가변 상태만 담는다.

use living_world_domain::EntityId;
use living_world_domain::character::Character;
use living_world_domain::ids::LocationId;
use living_world_domain::time::GameTime;
use living_world_domain::unit::{Army, PendingTamed, Tactic};
use living_world_protocol::{
    BattleId as ProtocolBattleId, Encounter, EventSeq, StateVersion, WorldEvent,
};
use living_world_rules::battle::{BattleId, RewardLedger};
use living_world_rules::capture::TameLedger;
use living_world_rules::movement::Travel;
use living_world_rules::random::SeededRandom;
use living_world_storage::{JobRecord, PersistedWorld, RoamerRecord};
use serde::{Deserialize, Serialize};

use super::errors::PersistError;
use crate::clock::ClockReading;
use crate::world::repository::EventLog;
use crate::world::scheduler::{JobKind, JobQueue, ScheduledJob};
use crate::world::types::WorldState;

/// 저장하는 가변 상태 (영속 계약: 필드를 지우거나 뜻을 바꾸면 새 마이그레이션·버전이 필요하다).
#[derive(Debug, Serialize, Deserialize)]
struct StateDoc {
    character: Character,
    army: Army,
    pending: PendingTamed,
    tactic: Tactic,
    last_job: u64,
    last_entity: u64,
    last_battle: u64,
    jobs_registered: u64,
    rng: u64,
    world_seed: u64,
    home: LocationId,
    travel: Option<Travel>,
    encounter: Option<Encounter>,
    encounter_cooldown_until: Option<GameTime>,
    rewards: Vec<u64>,
    tames: Vec<u64>,
    /// 진행 중이던 전투 `(전투 ID, 시드)`. 재시작하면 같은 전투를 자동 조종으로 끝까지 다시 돌려 확정한다 (D-018).
    #[serde(default)]
    battle: Option<(u64, u64)>,
}

/// 지금 상태를 저장본으로 만든다. 전투 중(또는 전투 시작 직전)이면 시계는 멈춘 것으로 적고 전투는 담지 않는다
/// (재시작하면 그 전투는 끊긴 것: 조우도 버린다).
///
/// # Errors
/// JSON 변환 실패 (일어나지 않아야 한다).
pub(super) fn capture(
    state: &WorldState,
    now: ClockReading,
) -> Result<PersistedWorld, PersistError> {
    let interrupted = state.battle.is_some() || state.engaging;
    let doc = StateDoc {
        character: state.character.clone(),
        army: state.army.clone(),
        pending: state.pending.clone(),
        tactic: state.tactic,
        last_job: state.last_job,
        last_entity: state.last_entity,
        last_battle: state.last_battle,
        jobs_registered: state.jobs.registered(),
        rng: state.rng.state(),
        world_seed: state.world_seed,
        home: state.home.clone(),
        travel: state.travel.clone(),
        encounter: state.encounter.clone(),
        encounter_cooldown_until: state.encounter_cooldown_until,
        rewards: state.rewards.paid().into_iter().map(|id| id.0).collect(),
        tames: state.tames.issued().into_iter().map(|id| id.0).collect(),
        battle: state
            .battle
            .zip(state.battle_seed)
            .map(|(id, seed)| (id.0, seed)),
    };
    let doc =
        serde_json::to_value(doc).map_err(|error| PersistError::Corrupt(error.to_string()))?;
    Ok(PersistedWorld {
        last_seq: state.events.last_seq().0,
        state_version: state.state_version.0,
        game_time: now.game_time.0,
        time_scale: now.time_scale,
        clock_running: !interrupted,
        saved_at_ms: now.server_time_ms,
        state: doc,
        jobs: state
            .jobs
            .entries()
            .into_iter()
            .map(|job| JobRecord {
                ordinal: job.seq,
                due: job.due.0,
                kind: job.kind.as_str().to_owned(),
            })
            .collect(),
        roamers: state
            .roamers
            .iter()
            .map(|roamer| RoamerRecord {
                roamer_id: roamer.id.0,
                respawn_at: roamer.respawn_at.map(|at| at.0),
            })
            .collect(),
    })
}

/// 저장본에서 상태를 되살린다. `base` 는 같은 정적 월드로 새로 만든 상태(지도·카탈로그·알림 채널)이고
/// `events` 는 저장소의 최근 이벤트(순번 순)다.
///
/// # Errors
/// 문서가 깨졌거나 모르는 작업 종류일 때.
pub(super) fn restore(
    mut base: WorldState,
    saved: &PersistedWorld,
    events: Vec<WorldEvent>,
) -> Result<WorldState, PersistError> {
    let doc: StateDoc = serde_json::from_value(saved.state.clone())
        .map_err(|error| PersistError::Corrupt(error.to_string()))?;
    let mut entries = Vec::with_capacity(saved.jobs.len());
    for job in &saved.jobs {
        let kind = JobKind::parse(&job.kind)
            .ok_or_else(|| PersistError::Corrupt(format!("모르는 작업 종류: {}", job.kind)))?;
        entries.push(ScheduledJob {
            due: GameTime(job.due),
            kind,
            seq: job.ordinal,
        });
    }
    base.character = doc.character;
    base.army = doc.army;
    base.pending = doc.pending;
    base.tactic = doc.tactic;
    base.state_version = StateVersion(saved.state_version);
    base.last_job = doc.last_job;
    base.last_entity = doc.last_entity;
    base.last_battle = doc.last_battle;
    base.jobs = JobQueue::restore(entries, doc.jobs_registered);
    base.rng = SeededRandom::from_state(doc.rng);
    base.world_seed = doc.world_seed;
    base.home = doc.home;
    base.travel = doc.travel;
    base.encounter = doc.encounter;
    base.encounter_cooldown_until = doc.encounter_cooldown_until;
    base.rewards = RewardLedger::from_paid(doc.rewards.into_iter().map(BattleId));
    base.tames = TameLedger::from_issued(doc.tames.into_iter().map(EntityId));
    base.battle = doc.battle.map(|(id, _)| ProtocolBattleId(id));
    base.battle_seed = doc.battle.map(|(_, seed)| seed);
    base.engaging = false;
    for roamer in &mut base.roamers {
        roamer.respawn_at = saved
            .roamers
            .iter()
            .find(|record| record.roamer_id == roamer.id.0)
            .and_then(|record| record.respawn_at)
            .map(GameTime);
    }
    base.events = EventLog::restore(events, EventSeq(saved.last_seq));
    Ok(base)
}

/// 시계 값(저장 시각·게임 시각)을 빼고 같은 상태인가: 바뀐 게 없으면 저장하지 않는다.
pub(super) fn same_state(a: &PersistedWorld, b: &PersistedWorld) -> bool {
    a.last_seq == b.last_seq
        && a.state_version == b.state_version
        && a.clock_running == b.clock_running
        && a.state == b.state
        && a.jobs == b.jobs
        && a.roamers == b.roamers
}
