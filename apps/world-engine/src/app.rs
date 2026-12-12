//! 앱 조립: 공유 상태, 라우터, 서버 기동과 종료 신호.

use std::collections::HashMap;
use std::error::Error;
use std::future::pending;
use std::sync::Arc;

use axum::Router;
use living_world_domain::world::{WorldError as StaticWorldError, static_world};
use tokio::net::TcpListener;
use tokio::signal;

use crate::clock::{Clock, ScaledClock};
use crate::config::Config;
use crate::health;
use crate::world::{self, DEV_WORLD_ID, WorldError, WorldStore, builtin_state};

/// 핸들러가 공유하는 상태: 월드 손잡이 표와 시계.
#[derive(Debug, Clone)]
pub struct AppState {
    worlds: Arc<HashMap<String, WorldStore>>,
    clock: Arc<dyn Clock>,
}

impl AppState {
    /// 월드 표와 시계로 만든다.
    pub fn new(worlds: HashMap<String, WorldStore>, clock: Arc<dyn Clock>) -> AppState {
        AppState {
            worlds: Arc::new(worlds),
            clock,
        }
    }

    /// 내장 정적 월드 한 개(`dev`)로 시작하는 상태 (tokio 런타임 안에서 부른다).
    ///
    /// # Errors
    /// 내장 월드 데이터가 깨졌을 때 `StaticWorldError`.
    pub fn dev(clock: Arc<dyn Clock>) -> Result<AppState, StaticWorldError> {
        let store = WorldStore::spawn(builtin_state()?);
        world::spawn_scheduler(store.clone(), Arc::clone(&clock));
        let worlds = HashMap::from([(DEV_WORLD_ID.to_owned(), store)]);
        Ok(AppState::new(worlds, clock))
    }

    pub(crate) fn world(&self, id: &str) -> Result<&WorldStore, WorldError> {
        self.worlds
            .get(id)
            .ok_or_else(|| WorldError::NotFound(id.to_owned()))
    }

    pub(crate) fn clock(&self) -> Arc<dyn Clock> {
        Arc::clone(&self.clock)
    }
}

/// 전체 라우터: 도메인별 라우터를 합친다.
pub fn router(state: AppState) -> Router {
    Router::new()
        .merge(health::router())
        .merge(world::router().with_state(state))
}

/// 서버를 띄우고 종료 신호(Ctrl-C, SIGTERM)까지 돈다.
///
/// # Errors
/// 월드 초기화, 바인드, 서버 실행 중 오류.
pub async fn run(config: Config) -> Result<(), Box<dyn Error>> {
    let start = static_world()?.start_time;
    let state = AppState::dev(Arc::new(ScaledClock::system(start, config.time_scale)))?;
    let listener = TcpListener::bind(config.bind_addr).await?;
    tracing::info!(addr = %config.bind_addr, "world-engine 대기 중");
    axum::serve(listener, router(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if signal::ctrl_c().await.is_err() {
            pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match signal::unix::signal(signal::unix::SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(_) => pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}
