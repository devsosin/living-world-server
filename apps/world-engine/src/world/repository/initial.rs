//! 시작 상태: 정적 월드 데이터에서 만든다.

use std::sync::Arc;

use living_world_ai_client::AiTelemetry;
use living_world_domain::character::Codex;
use living_world_domain::party::PartyBook;
use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};
use living_world_domain::unit::{PendingTamed, Tactic};
use living_world_domain::world::{StaticWorld, WorldError, static_world};
use living_world_protocol::StateVersion;
use living_world_rules::battle::RewardLedger;
use living_world_rules::capture::TameLedger;
use living_world_rules::random::SeededRandom;
use living_world_rules::trail::{EXPLORE_TICK_MINUTES, TrailIndex};
use tokio::sync::Notify;

use super::super::faction::{Politics, TICK_SECONDS};
use super::catalog::Catalog;
use super::chat::{ChatBook, ChatBus};
use super::event_copies::EventCopies;
use super::events::EventLog;
use super::idempotency::IdempotencyLog;
use super::nearby::NearbyBus;
use super::proposals::ProposalLedger;
use super::signal::ClientSignal;
use super::travel_log::TravelLog;
use crate::world::constants::{INITIAL_ENTITY_ID, INITIAL_STATE_VERSION, RNG_SEED};
use crate::world::persist::StartingKit;
use crate::world::roster::Roster;
use crate::world::scheduler::{JobKind, JobQueue};
use crate::world::types::{DialogueSession, WorldState};
use crate::world::usecase::{backfill_codex, next_midnight};

/// 정적 월드 한 벌에서 새 월드 상태를 만든다 (복제·변형한 월드도 같은 길로 시작한다).
/// 조우는 상태로만 남는다 (`WorldState::engage` 를 켜야 전투로 이어진다).
pub fn initial_state(world: StaticWorld) -> WorldState {
    let mut jobs = JobQueue::new();
    // 개인 주기 작업(주변 갱신·부대 정산·탐색 게이지)은 월드와 함께 돈다. 주변 갱신은 첫 처리가 기준 시각을 잡고 다음을 예약한다.
    schedule_personal(&mut jobs, GameTime(0), world.start_time);
    // 세력 틱은 시작 시각 + 6 게임시간에 처음 돈다. 처리하면서 스스로 다음을 예약한다.
    jobs.schedule(
        GameTime(world.start_time.0 + TICK_SECONDS),
        JobKind::FactionTick,
    );
    let roster = Roster::new(world.character.id.0);
    jobs.adopt(world.character.id.0);
    let mut state = WorldState {
        roster,
        parties: PartyBook::default(),
        map: world.map,
        character: world.character,
        army: world.army,
        pending: PendingTamed::empty(),
        pending_loot: Vec::new(),
        tactic: Tactic::default(),
        formation: Vec::new(),
        state_version: StateVersion(INITIAL_STATE_VERSION),
        last_job: 0,
        events: EventLog::new(),
        idempotency: IdempotencyLog::new(),
        jobs,
        travel: None,
        encounter: None,
        battle: None,
        battle_seed: None,
        away: None,
        dialogue: DialogueSession::default(),
        offers: Vec::new(),
        ai: AiTelemetry::default(),
        proposals: ProposalLedger::new(),
        signal: ClientSignal::default(),
        event_copies: EventCopies::default(),
        starting: StartingKit::default(),
        chat: ChatBook::default(),
        chat_feed: ChatBus::new(),
        auto_training: None,
        rng: SeededRandom::new(RNG_SEED),
        catalog: Catalog {
            species: world.species,
            tables: world.encounter_tables,
            skills: world.skills,
            items: world.items,
            drop_tables: world.drop_tables,
            shops: world.shops,
            taverns: world.taverns,
            npcs: world.npcs,
            trail_index: TrailIndex::new(&world.trails, &world.dungeons),
            trails: world.trails,
            hidden_locations: world.hidden_locations,
            dungeons: world.dungeons,
            version: world.catalog_version,
            classes: world.classes,
            variant_titles: world.variant_titles,
            variant_traits: world.variant_traits,
            unit_jobs: world.unit_jobs,
            training: world.training,
            training_stages: world.training_stages,
            scenes: world.scenes,
            ..Catalog::default()
        },
        politics: Politics::new(world.factions, world.territories, RNG_SEED),
        last_entity: INITIAL_ENTITY_ID,
        last_battle: 0,
        home: world.start_location,
        rewards: RewardLedger::default(),
        tames: TameLedger::default(),
        engage: None,
        engaging: false,
        encounter_cooldown_until: None,
        roamers: world.roamers,
        world_seed: RNG_SEED,
        nearby: NearbyBus::new(),
        travel_log: TravelLog::default(),
        stamina_mark: GameTime(0),
        activity_time: GameTime(0),
        catching_up: false,
        paused: false,
        rest: None,
        resume: None,
        vitals_mark: world.start_time,
        approach: None,
        contact: None,
        locks: Default::default(),
        last_trade: None,
        last_run: 0,
        codex: Codex::default(),
        investigating_until: None,
    };
    backfill_codex(&mut state);
    state.starting = StartingKit::of(&state);
    state
}

/// 캐릭터 한 명의 주기 작업을 예약한다 (초점이 그 캐릭터여야 한다): 주변 갱신은 `nearby_at`, 부대 정산은 `from` 뒤 첫 게임 자정(D-033),
/// 탐색 게이지 틱은 `from` + 10 게임분 (D-097). 처리하면서 스스로 다음을 예약한다.
pub(crate) fn schedule_personal(jobs: &mut JobQueue, nearby_at: GameTime, from: GameTime) {
    jobs.schedule(nearby_at, JobKind::NearbyRefresh);
    jobs.schedule(next_midnight(from), JobKind::UpkeepTick);
    jobs.schedule(
        GameTime(from.0 + EXPLORE_TICK_MINUTES * SECONDS_PER_MINUTE),
        JobKind::ExplorationTick,
    );
}

/// 내장 정적 월드의 시작 상태.
///
/// # Errors
/// 내장 데이터가 깨졌을 때 `WorldError`.
pub fn builtin_state() -> Result<WorldState, WorldError> {
    static_world().map(initial_state)
}

/// 조우가 전투로 이어지는 내장 월드: 난수 시드를 고르고(없으면 기본값) 전투 시작 알림을 켠다.
///
/// # Errors
/// 내장 데이터가 깨졌을 때 `WorldError`.
pub fn playable_state(seed: Option<u64>) -> Result<WorldState, WorldError> {
    playable_state_from(static_world()?, seed)
}

/// 주어진 정적 월드(예: DB 카탈로그에서 만든 것)로 `playable_state` 와 같은 상태를 만든다.
///
/// # Errors
/// 현재는 실패하지 않지만 `playable_state` 와 같은 모양을 유지한다.
pub fn playable_state_from(
    world: StaticWorld,
    seed: Option<u64>,
) -> Result<WorldState, WorldError> {
    let mut state = initial_state(world);
    if let Some(seed) = seed {
        state.rng = SeededRandom::new(seed);
        state.world_seed = seed;
        state.politics.reseed(seed);
    }
    state.engage = Some(Arc::new(Notify::new()));
    Ok(state)
}
