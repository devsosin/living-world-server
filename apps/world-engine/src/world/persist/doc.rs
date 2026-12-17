//! 월드 상태 ↔ 저장 문서. 정적 데이터(지도·카탈로그·배회 개체 정의)는 담지 않고 가변 상태만 담는다.

use living_world_domain::EntityId;
use living_world_domain::character::{Character, Codex};
use living_world_domain::event::WorldEvent as Incident;
use living_world_domain::faction::Faction;
use living_world_domain::ids::LocationId;
use living_world_domain::item::PendingLoot;
use living_world_domain::roamer::RoamerId;
use living_world_domain::territory::Territory;
use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};
use living_world_domain::unit::{Army, FormationCell, PendingTamed, Tactic};
use living_world_protocol::{
    BattleId as ProtocolBattleId, ClassOffer, Encounter, EventSeq, EventStaging, StateVersion,
    WorldEvent,
};
use living_world_rules::battle::{BattleId, RewardLedger};
use living_world_rules::capture::TameLedger;
use living_world_rules::movement::{ResumeMove, Travel};
use living_world_rules::random::SeededRandom;
use living_world_rules::recovery::RestState;
use living_world_rules::trail::EXPLORE_TICK_MINUTES;
use living_world_storage::{DocRecord, JobRecord, PersistedWorld, RoamerRecord};
use serde::{Deserialize, Serialize};

use super::errors::{PersistError, STATS_SCHEMA};
use super::relocate::{MAP_REVISION, relocate};
use crate::clock::ClockReading;
use crate::world::faction::TICK_SECONDS;
use crate::world::repository::{EventLog, ProposalLedger, ProposalLedgerDoc};
use crate::world::scheduler::{JobKind, JobQueue, ScheduledJob};
use crate::world::types::WorldState;
use crate::world::usecase::{backfill_codex, next_midnight, reconcile_offers};
use crate::world::war::ActiveWar;

/// 저장하는 가변 상태 (영속 계약: 필드를 지우거나 뜻을 바꾸면 새 마이그레이션·버전이 필요하다).
#[derive(Debug, Serialize, Deserialize)]
struct StateDoc {
    /// 스탯 체계 버전 (design/33, D-140). 옛 저장본에는 없어 0 이고, 지금 버전보다 낮으면 불러오지 않는다(초기화).
    #[serde(default)]
    stats_schema: u32,
    /// 지도 개정 번호 (D-075). 옛 저장본에는 없어 0 이고, 읽을 때 한 번 위치를 옮긴다.
    #[serde(default)]
    map_revision: u32,
    character: Character,
    army: Army,
    pending: PendingTamed,
    tactic: Tactic,
    /// 전술 진형 (SRV-128). 옛 저장본에는 없다 (진형 없음: 자동 배치).
    #[serde(default)]
    formation: Vec<FormationCell>,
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
    /// 진행 중인 조우가 배회 개체에서 온 것이면 그 번호 (재시작 뒤에도 같은 개체 변이를 다시 만들려고 저장한다). 옛 저장본에는 없다.
    #[serde(default)]
    contact: Option<u32>,
    /// 마지막으로 발급한 사건 번호와 세력 난수 상태 (SRV-39). 옛 저장본에는 없다.
    #[serde(default)]
    last_event: u64,
    #[serde(default)]
    politics_rng: Option<u64>,
    /// 진행 중인 국경전 (SRV-41): 단계·전선·분대 병력·다음 만기. 옛 저장본에는 없다 (전쟁 없음).
    #[serde(default)]
    wars: Vec<ActiveWar>,
    /// 스태미나를 마지막으로 확정한 게임 시각 (SRV-44). 옛 저장본에는 없다 (저장 시각으로 본다).
    #[serde(default)]
    stamina_mark: Option<GameTime>,
    /// 진행 중인 휴식과 HP·MP 확정 시각 (SRV-61). 옛 저장본에는 없다 (쉬지 않음, 저장 시각으로 본다).
    #[serde(default)]
    rest: Option<RestState>,
    #[serde(default)]
    vitals_mark: Option<GameTime>,
    /// 이어 갈 이동 (SRV-62). 옛 저장본에는 없다.
    #[serde(default)]
    resume: Option<ResumeMove>,
    /// 보류 전리품 (SRV-93). 옛 저장본에는 없다 (보류 없음).
    #[serde(default)]
    pending_loot: Vec<PendingLoot>,
    /// 마지막 거래 키 (SRV-96). 옛 저장본에는 없다.
    #[serde(default)]
    last_trade: Option<String>,
    /// 마지막으로 시작한 던전 런 번호 (SRV-97). 옛 저장본에는 없다.
    #[serde(default)]
    last_run: u64,
    /// 도감 발견 기록 (SRV-129). 옛 저장본에는 없다 (가진 것에서 파생해 채운다).
    #[serde(default)]
    codex: Codex,
    /// 알린 직업 제안 (SRV-173). 옛 저장본에는 없다 (복원 때 한 번 다시 평가한다).
    #[serde(default)]
    offers: Vec<ClassOffer>,
    /// 평가한 AI 제안 장부: 본 제안 ID 와 `proposal_decided` 기록 (#329). 옛 저장본에는 없다 (빈 장부).
    #[serde(default)]
    proposals: ProposalLedgerDoc,
    /// AI 가 쓴 이벤트 연출 서술 `(순번, 서술)` (#329). 옛 저장본에는 없다 (모두 템플릿).
    #[serde(default)]
    stagings: Vec<(EventSeq, EventStaging)>,
    /// World AI 가 연 사건의 시작 시각 (콘텐츠 예산, SRV-69). 옛 저장본에는 없다.
    #[serde(default)]
    ai_events: Vec<GameTime>,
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
        stats_schema: STATS_SCHEMA,
        map_revision: MAP_REVISION,
        character: state.character.clone(),
        army: state.army.clone(),
        pending: state.pending.clone(),
        tactic: state.tactic,
        formation: state.formation.clone(),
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
        contact: state.contact.map(|id| id.0),
        battle: state
            .battle
            .zip(state.battle_seed)
            .map(|(id, seed)| (id.0, seed)),
        last_event: state.politics.last_event,
        politics_rng: Some(state.politics.rng.state()),
        wars: state.politics.wars.clone(),
        stamina_mark: Some(state.stamina_mark),
        rest: state.rest,
        vitals_mark: Some(state.vitals_mark),
        resume: state.resume.clone(),
        pending_loot: state.pending_loot.clone(),
        last_trade: state.last_trade.clone(),
        last_run: state.last_run,
        codex: state.codex.clone(),
        offers: state.offers.clone(),
        proposals: state.proposals.to_doc(),
        stagings: state.events.ai_stagings(),
        ai_events: state.politics.ai_events.clone(),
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
        factions: docs(&state.politics.factions, |f| {
            (f.id.0.clone(), String::new())
        })?,
        territories: docs(&state.politics.territories, |t| {
            (t.region.0.clone(), String::new())
        })?,
        incidents: docs(&state.politics.events, |e| (e.id.0.clone(), state_tag(e)))?,
    })
}

fn state_tag(event: &Incident) -> String {
    serde_json::to_value(event.state)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// 값 목록을 `(키, 표식)` 이 붙은 문서 목록으로 만든다 (저장 순서 = 목록 순서).
fn docs<T: Serialize>(
    items: &[T],
    key: impl Fn(&T) -> (String, String),
) -> Result<Vec<DocRecord>, PersistError> {
    items
        .iter()
        .map(|item| {
            let (key, tag) = key(item);
            let doc = serde_json::to_value(item)
                .map_err(|error| PersistError::Corrupt(error.to_string()))?;
            Ok(DocRecord { key, tag, doc })
        })
        .collect()
}

/// 문서 목록에서 값 목록을 되살린다.
fn undocs<T: for<'de> Deserialize<'de>>(records: &[DocRecord]) -> Result<Vec<T>, PersistError> {
    records
        .iter()
        .map(|record| {
            serde_json::from_value(record.doc.clone())
                .map_err(|error| PersistError::Corrupt(format!("{}: {error}", record.key)))
        })
        .collect()
}

/// 저장본 문서를 읽는다. 옛 스탯 체계의 저장본은 이행하지 않고 거부한다 (D-140: 저장된 캐릭터는 초기화).
fn read_doc(saved: &PersistedWorld) -> Result<StateDoc, PersistError> {
    let doc: StateDoc = serde_json::from_value(saved.state.clone())
        .map_err(|error| PersistError::Corrupt(error.to_string()))?;
    if doc.stats_schema < STATS_SCHEMA {
        return Err(PersistError::LegacyCharacter {
            found: doc.stats_schema,
            required: STATS_SCHEMA,
        });
    }
    Ok(doc)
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
    let doc = read_doc(saved)?;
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
    // PHASE 1 저장본은 `skill_progress` 가 없다: `skills` 를 발견한 스킬로 옮긴다 (SRV-95, #145).
    base.character.migrate_skills();
    base.army = doc.army;
    base.army.set_level(base.character.level);
    base.pending = doc.pending;
    base.tactic = doc.tactic;
    base.formation = doc.formation;
    base.state_version = StateVersion(saved.state_version);
    base.last_job = doc.last_job;
    base.last_entity = doc.last_entity;
    base.last_battle = doc.last_battle;
    // 세력 틱이 생기기 전의 저장본에는 틱 예약이 없다: 저장 시각 뒤 한 주기로 이어 붙인다.
    if entries.iter().all(|job| job.kind != JobKind::FactionTick) {
        let registered = entries.iter().map(|job| job.seq).max().unwrap_or(0) + 1;
        entries.push(ScheduledJob {
            due: GameTime(saved.game_time + TICK_SECONDS),
            kind: JobKind::FactionTick,
            seq: registered,
        });
    }
    // 부대 정산이 생기기 전의 저장본에는 정산 예약이 없다: 저장 시각 뒤 첫 게임 자정부터 시작한다.
    if entries.iter().all(|job| job.kind != JobKind::UpkeepTick) {
        let registered = entries.iter().map(|job| job.seq).max().unwrap_or(0) + 1;
        entries.push(ScheduledJob {
            due: next_midnight(GameTime(saved.game_time)),
            kind: JobKind::UpkeepTick,
            seq: registered,
        });
    }
    // 자동 발견 틱이 생기기 전의 저장본에는 예약이 없다: 저장 시각 뒤 한 주기로 이어 붙인다.
    if entries
        .iter()
        .all(|job| job.kind != JobKind::ExplorationTick)
    {
        let registered = entries.iter().map(|job| job.seq).max().unwrap_or(0) + 1;
        entries.push(ScheduledJob {
            due: GameTime(saved.game_time + EXPLORE_TICK_MINUTES * SECONDS_PER_MINUTE),
            kind: JobKind::ExplorationTick,
            seq: registered,
        });
    }
    base.jobs = JobQueue::restore(entries, doc.jobs_registered);
    base.rng = SeededRandom::from_state(doc.rng);
    base.world_seed = doc.world_seed;
    base.home = doc.home;
    base.travel = doc.travel;
    base.stamina_mark = doc.stamina_mark.unwrap_or(GameTime(saved.game_time));
    base.rest = doc.rest;
    base.resume = doc.resume;
    if doc.map_revision < MAP_REVISION {
        relocate(&mut base);
    }
    base.pending_loot = doc.pending_loot;
    base.last_trade = doc.last_trade;
    base.last_run = doc.last_run;
    base.codex = doc.codex;
    base.offers = doc.offers;
    base.proposals = ProposalLedger::from_doc(doc.proposals);
    backfill_codex(&mut base);
    base.vitals_mark = doc.vitals_mark.unwrap_or(GameTime(saved.game_time));
    base.encounter = doc.encounter;
    base.encounter_cooldown_until = doc.encounter_cooldown_until;
    base.rewards = RewardLedger::from_paid(doc.rewards.into_iter().map(BattleId));
    base.tames = TameLedger::from_issued(doc.tames.into_iter().map(EntityId));
    base.battle = doc.battle.map(|(id, _)| ProtocolBattleId(id));
    base.contact = doc.contact.map(RoamerId);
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
    // 세력 저장이 없던 옛 저장본은 정적 월드의 시작 세력을 그대로 둔다.
    if !saved.factions.is_empty() {
        base.politics.factions = undocs::<Faction>(&saved.factions)?;
        base.politics.territories = undocs::<Territory>(&saved.territories)?;
        base.politics.events = undocs::<Incident>(&saved.incidents)?;
        base.politics.last_event = doc.last_event;
        base.politics.wars = doc.wars;
    }
    base.politics.ai_events = doc.ai_events;
    if let Some(rng) = doc.politics_rng {
        base.politics.rng = SeededRandom::from_state(rng);
    }
    base.events = EventLog::restore(events, EventSeq(saved.last_seq));
    base.events.apply_stagings(doc.stagings);
    reconcile_offers(&mut base);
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
        && a.factions == b.factions
        && a.territories == b.territories
        && a.incidents == b.incidents
}
