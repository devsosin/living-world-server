//! 시작 조립: 메모리 모드와 영속 모드(PostgreSQL)를 같은 길로 고른다.
//! 영속 모드 순서: DB 연결 → 마이그레이션 → 카탈로그 시드 적용 → 저장본 복원 → 오프라인 따라잡기(D-009) → 시계 시작 → 저장 태스크 → (엔진이 수신 시작).

use std::error::Error;
use std::sync::Arc;

use living_world_domain::world::{seed_rows, static_world};
use living_world_protocol::{CatchUpReason, EventSeq};
use living_world_rules::battle::BattleConfig;
use living_world_storage::{CatalogStore, PgStorage, WorldStorage};

use crate::app::AppState;
use crate::clock::{Clock, RealTime, ScaledClock, SystemTime};
use crate::config::Config;
use crate::world::{self, DEV_WORLD_ID, Persister, SavedClock, WorldState};

/// 설정대로 앱 상태를 만든다 (tokio 런타임 안에서 부른다). `DATABASE_URL` 이 있으면 영속 모드다.
///
/// # Errors
/// 월드 데이터·DB 연결·마이그레이션·복원 오류.
pub async fn build(config: &Config) -> Result<AppState, Box<dyn Error>> {
    let Some(url) = &config.database_url else {
        let start = static_world()?.start_time;
        let clock = Arc::new(ScaledClock::system(start, config.time_scale));
        return Ok(AppState::playable(clock, config.seed)?);
    };
    let storage = PgStorage::connect(url).await?;
    storage.migrate().await?;
    let seed = seed_rows()?;
    let report = storage
        .apply_catalog(&seed, config.source_commit.as_deref())
        .await?;
    tracing::info!(
        catalog_version = report.catalog_version,
        content_hash = %report.content_hash,
        changed_rows = report.changes.len(),
        "카탈로그 시드를 적용했다 (catalog 스키마만 바뀐다)"
    );
    persisted(
        Arc::new(storage),
        Arc::new(SystemTime::new()),
        config.time_scale,
        config.seed,
    )
    .await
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
    let fresh_start = static_world()?.start_time;
    let base = world::playable_state(seed)?;
    let mut opened = world::open(&storage, DEV_WORLD_ID, base).await?;
    // 저장소가 이미 가진 마지막 이벤트: 따라잡기·전투 종결로 새로 생기는 이벤트는 이 뒤부터 저장한다.
    let stored_seq = EventSeq(opened.state.events.last_seq().0);
    let start = match opened.saved {
        None => fresh_start,
        Some(saved) => {
            let from = world::away_mark(&opened.state, saved.game_time);
            let saved = resolve_interrupted_battle(&mut opened.state, saved);
            let plan = world::plan(saved, source.unix_ms(), time_scale);
            let report = world::catch_up(&mut opened.state, plan.start);
            world::summarize(&mut opened.state, from, CatchUpReason::Restart, plan.start);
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
    let persister = Persister::spawn(
        DEV_WORLD_ID.to_owned(),
        storage,
        Arc::clone(&clock),
        stored_seq,
    );
    Ok(AppState::playable_with(
        clock,
        opened.state,
        Some(persister),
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
