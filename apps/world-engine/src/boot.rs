//! 시작 조립: 메모리 모드와 영속 모드(PostgreSQL)를 같은 길로 고른다.
//! 영속 모드 순서: DB 연결 → 마이그레이션 → 카탈로그 시드 적용 → 저장본 복원 → 오프라인 따라잡기(D-009) → 시계 시작 → 저장 태스크 → (엔진이 수신 시작).

use std::error::Error;
use std::process;
use std::sync::Arc;

use living_world_ai_client::AiTelemetry;
use living_world_domain::world::{
    StaticWorld, seed_rows, static_world, static_world_from_rows, static_world_from_seed,
};
use living_world_protocol::{AiMode, CatchUpReason};
use living_world_rules::battle::BattleConfig;
use living_world_storage::{
    AccountStore, AiUsageStore, AiWorkerStatusStore, BattleRecordStore, CatalogStore,
    CharacterRegistry, ChatStore, CommandQueue, OpsStore, PgStorage, ProposalReviewStore,
    WorldStorage,
};

use crate::app::AppState;
use crate::clock::{Clock, RealTime, ScaledClock, SystemTime};
use crate::config::{Config, SchedulerMode};
use crate::world::{
    self, CommandSource, DEV_WORLD_ID, Persister, SavedClock, Scheduler, WorldState,
};

/// 설정대로 앱 상태를 만든다 (tokio 런타임 안에서 부른다). `DATABASE_URL` 이 있으면 영속 모드다.
///
/// # Errors
/// 월드 데이터·DB 연결·마이그레이션·복원 오류.
pub async fn build(config: &Config) -> Result<AppState, Box<dyn Error>> {
    let mut app = build_world(config).await?;
    if let Some(requested) = config.ai.downgraded_from {
        // 키 값은 읽지도 찍지도 않는다: 없다는 사실만 알린다.
        tracing::warn!(
            requested = ?requested,
            "AI 공급자 키가 없어 AI 를 끈다 (규칙·템플릿으로 계속 돈다)"
        );
    }
    tracing::info!(mode = ?config.ai.mode, "AI 모드");
    app.set_ai(AiTelemetry::from_config(&config.ai)).await?;
    app.set_admin_token(config.admin_token.clone());
    app.set_signup(config.signup).await?;
    if config.ai.mode != AiMode::Off {
        app.set_ai_chief(config.ai_chief.clone()).await?;
    }
    Ok(app)
}

async fn build_world(config: &Config) -> Result<AppState, Box<dyn Error>> {
    let Some(url) = &config.database_url else {
        let start = static_world()?.start_time;
        let clock = Arc::new(ScaledClock::system(start, config.time_scale));
        return Ok(AppState::playable(clock, config.seed)?);
    };
    let storage = Arc::new(PgStorage::connect(url).await?);
    storage.migrate().await?;
    let catalog = load_catalog_world(storage.as_ref(), config.source_commit.as_deref()).await?;
    let scheduler = match config.scheduler {
        SchedulerMode::InProcess => Scheduler::InProcess,
        SchedulerMode::External => Scheduler::External(CommandSource {
            queue: Arc::clone(&storage) as Arc<dyn CommandQueue>,
            world_id: DEV_WORLD_ID.to_owned(),
            consumer: format!("world-engine-{}", process::id()),
            reviews: Arc::clone(&storage) as Arc<dyn ProposalReviewStore>,
        }),
    };
    let records: Arc<dyn BattleRecordStore> = Arc::clone(&storage) as Arc<dyn BattleRecordStore>;
    let ai_usage: Arc<dyn AiUsageStore> = Arc::clone(&storage) as Arc<dyn AiUsageStore>;
    let ai_worker_status: Arc<dyn AiWorkerStatusStore> =
        Arc::clone(&storage) as Arc<dyn AiWorkerStatusStore>;
    let reviews: Arc<dyn ProposalReviewStore> =
        Arc::clone(&storage) as Arc<dyn ProposalReviewStore>;
    let registry: Arc<dyn CharacterRegistry> = Arc::clone(&storage) as Arc<dyn CharacterRegistry>;
    let accounts: Arc<dyn AccountStore> = Arc::clone(&storage) as Arc<dyn AccountStore>;
    let chat: Arc<dyn ChatStore> = Arc::clone(&storage) as Arc<dyn ChatStore>;
    let ops: Arc<dyn OpsStore> = Arc::clone(&storage) as Arc<dyn OpsStore>;
    // 일시정지는 재시작을 넘어 이어진다: 따라잡기 전에 읽는다.
    let paused = ops
        .pause_state(DEV_WORLD_ID)
        .await?
        .is_some_and(|state| state.paused);
    let app = persisted_using(
        catalog,
        storage,
        Arc::new(SystemTime::new()),
        config.time_scale,
        config.seed,
        scheduler,
        paused,
    )
    .await?
    .with_records(records)
    .with_ai_usage(ai_usage)
    .with_ai_worker_status(ai_worker_status)
    .with_reviews(reviews)
    .with_characters(Arc::clone(&registry))
    .with_accounts(accounts, config.client_ip)
    .with_chat_store(chat)
    .with_ops_store(ops);
    app.sync_owners().await?;
    app.sync_chat().await?;
    Ok(app)
}

/// 저장소에서 월드를 되살려(없으면 새로 만들어) 영속 모드 앱 상태를 만든다. 시간 출처를 주입할 수 있다 (시험).
///
/// # Errors
/// 월드 데이터나 저장본 복원 오류.
pub async fn persisted(
    storage: Arc<dyn WorldStorage>,
    source: Arc<dyn RealTime>,
    time_scale: f64,
    seed: Option<u64>,
) -> Result<AppState, Box<dyn Error>> {
    persisted_with(static_world()?, storage, source, time_scale, seed).await
}

/// `persisted` 와 같되 정적 월드(카탈로그)를 주입한다. 엔진은 DB 에서 읽은 카탈로그로 부른다.
///
/// # Errors
/// 월드 데이터나 저장본 복원 오류.
pub async fn persisted_with(
    catalog: StaticWorld,
    storage: Arc<dyn WorldStorage>,
    source: Arc<dyn RealTime>,
    time_scale: f64,
    seed: Option<u64>,
) -> Result<AppState, Box<dyn Error>> {
    persisted_using(
        catalog,
        storage,
        source,
        time_scale,
        seed,
        Scheduler::InProcess,
        false,
    )
    .await
}

/// `persisted_with` 에 스케줄러 종류를 고른다 (바깥 scheduler-worker 를 쓰려면 `Scheduler::External`).
/// `paused` 는 저장소가 가진 운영자 일시정지 상태다: 켜져 있으면 꺼져 있던 시간을 따라잡지 않고 시계를 멈춘 채 시작한다 (SRV-78).
///
/// # Errors
/// 월드 데이터나 저장본 복원 오류.
pub async fn persisted_using(
    catalog: StaticWorld,
    storage: Arc<dyn WorldStorage>,
    source: Arc<dyn RealTime>,
    time_scale: f64,
    seed: Option<u64>,
    scheduler: Scheduler,
    paused: bool,
) -> Result<AppState, Box<dyn Error>> {
    let fresh_start = catalog.start_time;
    let base = world::playable_state_from(catalog, seed)?;
    let mut opened = world::open(&storage, DEV_WORLD_ID, base).await?;
    // 저장소가 이미 가진 캐릭터별 마지막 이벤트: 따라잡기·전투 종결로 새로 생기는 이벤트는 이 뒤부터 저장한다.
    let stored_seq = opened.state.event_marks();
    let start = match opened.saved {
        None => fresh_start,
        Some(saved) => {
            let from = world::away_marks(&mut opened.state, saved.game_time);
            let saved = resolve_interrupted_battle(&mut opened.state, saved);
            // 일시정지 중에 꺼졌다면 그 시간은 따라잡지 않는다.
            let saved = if paused { saved.halted() } else { saved };
            let plan = world::plan(saved, source.unix_ms(), time_scale);
            let report = world::catch_up(&mut opened.state, plan.start);
            world::summarize_all(&mut opened.state, &from, CatchUpReason::Restart, plan.start);
            tracing::info!(
                offline_real_ms = plan.offline_real_ms,
                caught_up_game_seconds = plan.game_seconds,
                capped = plan.capped,
                events_added = report.events_added,
                state_version = report.state_version_after,
                "저장된 월드를 복원하고 꺼진 시간을 따라잡았다"
            );
            plan.start
        }
    };
    let clock: Arc<dyn Clock> = Arc::new(ScaledClock::new(source, start, time_scale));
    if paused {
        opened.state.paused = true;
        clock.pause();
        tracing::warn!("운영자 일시정지 상태로 시작한다 (재개 전까지 시계가 멈춰 있다)");
    }
    let persister = Persister::spawn(
        DEV_WORLD_ID.to_owned(),
        storage,
        Arc::clone(&clock),
        stored_seq,
    );
    Ok(AppState::playable_scheduled(
        clock,
        opened.state,
        Some(persister),
        scheduler,
    ))
}

/// 재시작으로 끊긴 전투가 있으면 자동 조종으로 끝까지 다시 돌려 확정한다 (D-018). 따라잡기는 그 뒤에 잇는다.
/// 전투가 멈춰 있던 시간(틱 수 × 틱 간격)은 오프라인 시간에서 뺀 시계를 돌려준다.
fn resolve_interrupted_battle(state: &mut WorldState, saved: SavedClock) -> SavedClock {
    let Some(report) = world::resolve_interrupted(state, saved.game_time) else {
        return saved;
    };
    let config = BattleConfig::default();
    let tick_ms = 1_000 / u64::from(config.ticks_per_second.max(1));
    tracing::info!(
        ticks = report.ticks,
        "끊긴 전투를 끝까지 다시 돌려 확정했다"
    );
    saved.after_battle(u64::from(report.ticks) * tick_ms)
}

/// 시드를 DB 에 멱등 적용한 뒤 DB 에서 카탈로그를 읽어 정적 월드를 만든다 (design/27, D-046 B).
/// 요청마다 DB 를 읽지 않는다: 시작 때 한 번만 읽고, 바뀐 값은 재시작 뒤 반영된다.
///
/// # Errors
/// 시드·DB 오류, 또는 DB 의 카탈로그가 나머지 월드 데이터와 맞지 않을 때.
pub async fn load_catalog_world<S>(
    storage: &S,
    source_commit: Option<&str>,
) -> Result<StaticWorld, Box<dyn Error>>
where
    S: CatalogStore + ?Sized,
{
    // 시드가 먼저 온전한 월드를 이루는지 확인해, 깨진 시드는 DB 에 쓰기 전에 막는다.
    static_world_from_seed()?;
    let report = storage.apply_catalog(&seed_rows()?, source_commit).await?;
    let snapshot = storage.load_catalog().await?;
    let mut world = static_world_from_rows(&snapshot.world_rows())?;
    world.catalog_version = u32::try_from(snapshot.catalog_version).unwrap_or(0);
    tracing::info!(
        catalog_version = snapshot.catalog_version,
        content_hash = %snapshot.content_hash,
        changed_rows = report.changes.len(),
        "DB 카탈로그를 읽어 정적 월드를 만들었다"
    );
    Ok(world)
}
