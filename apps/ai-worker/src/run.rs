//! ai-worker 실행: AI 모드에 맞는 게이트웨이를 만들고 종료 신호까지 기다린다.
//! 계층별 호출 주기·입력 요약 구동은 Chief(SRV-68)·World(SRV-69) 이슈가 `propose_and_submit` 위에 얹는다.

use std::env;
use std::sync::Arc;

use living_world_ai_client::{AiGateway, AiTelemetry, BuildError, build_client};
use living_world_storage::{AiUsageStore, PgStorage, StorageError};
use thiserror::Error;
use tokio::signal;

use crate::config::Config;
use crate::usage::{flush, spawn_flusher};

/// 실행 중 오류.
#[derive(Debug, Error)]
pub enum RunError {
    #[error(transparent)]
    Client(#[from] BuildError),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// 설정대로 시작하고 종료 신호(Ctrl-C)까지 기다린다. `AI_MODE=off` 면 DB 도 AI 도 건드리지 않는다.
///
/// # Errors
/// LLM 클라이언트를 만들지 못했거나 DB 연결에 실패했을 때.
pub async fn run(config: Config) -> Result<(), RunError> {
    if let Some(requested) = config.ai.downgraded_from {
        // 키 값은 읽지도 찍지도 않는다: 없다는 사실만 알린다.
        tracing::warn!(requested = ?requested, "AI 공급자 키나 설정이 없어 AI 를 끈다 (규칙·템플릿으로 계속 돈다)");
    }
    let telemetry = AiTelemetry::from_config(&config.ai);
    let client = build_client(&config.ai, |key| env::var(key).ok(), &telemetry)?;
    let gateway = AiGateway::new(client, config.ai.clone(), telemetry.clone());
    let queue = match &config.database_url {
        Some(url) => {
            let storage = Arc::new(PgStorage::connect(url).await?);
            storage.migrate().await?;
            Some(storage)
        }
        None => None,
    };
    // 사용량 합계는 DB 가 있을 때만 내보낸다 (D-118): 호출 경로는 저장소를 기다리지 않는다.
    let flusher = queue.as_ref().map(|storage| {
        let store: Arc<dyn AiUsageStore> = Arc::clone(storage) as Arc<dyn AiUsageStore>;
        (
            Arc::clone(&store),
            spawn_flusher(telemetry.clone(), store, config.world_id.clone()),
        )
    });
    tracing::info!(mode = ?config.ai.mode, world = %config.world_id, ?gateway, "ai-worker 대기 중");
    let _ = signal::ctrl_c().await;
    if let Some((store, task)) = flusher {
        task.abort();
        flush(&telemetry, store.as_ref(), &config.world_id).await;
    }
    Ok(())
}
