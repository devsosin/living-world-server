//! 앱 조립: 공유 상태, 라우터, 서버 기동과 종료 신호.

use std::collections::HashMap;
use std::error::Error;
use std::future::pending;
use std::sync::Arc;

use axum::Router;
use living_world_domain::world::{WorldError as StaticWorldError, static_world};
use living_world_protocol::{BattleMessage, BattleStartInfo};
use tokio::net::TcpListener;
use tokio::signal;
use tokio::sync::watch;

use crate::battle::{self, BattleRegistry, StartBattle};
use crate::clock::{Clock, ScaledClock};
use crate::config::Config;
use crate::health;
use crate::world::{self, DEV_WORLD_ID, WorldError, WorldStore, builtin_state};
use crate::ws;

/// 핸들러가 공유하는 상태: 월드 손잡이 표와 시계.
#[derive(Debug, Clone)]
pub struct AppState {
    worlds: Arc<HashMap<String, WorldStore>>,
    clock: Arc<dyn Clock>,
    battles: BattleRegistry,
    shutdown: Arc<watch::Sender<bool>>,
}

impl AppState {
    /// 월드 표와 시계로 만든다.
    pub fn new(worlds: HashMap<String, WorldStore>, clock: Arc<dyn Clock>) -> AppState {
        AppState {
            worlds: Arc::new(worlds),
            clock,
            battles: BattleRegistry::new(),
            shutdown: Arc::new(watch::channel(false).0),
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

    /// 월드의 구독자에게 전투 프레임·스냅샷을 보낸다 (`seq` 없음, 재전송 없음; 틱 루프는 `battle` 모듈이 낸다).
    ///
    /// # Errors
    /// 월드가 없으면 `WorldError::NotFound`.
    pub fn publish_battle(&self, world_id: &str, message: BattleMessage) -> Result<(), WorldError> {
        self.world(world_id)?.publish_battle(message);
        Ok(())
    }

    /// 월드에서 전투를 시작한다: `battle_started` 이벤트, 월드 시계 정지, 틱 루프 기동.
    /// 끝나면 `battle_ended` 이벤트와 함께 시계가 재개되고 `StartBattle::on_end` 훅이 불린다
    /// (조우 연결·보상 반영은 server#13). tokio 런타임 안에서 부른다.
    ///
    /// # Errors
    /// 월드가 없거나, 이미 전투 중이거나, 참가자가 올바르지 않으면 `WorldError`.
    pub async fn start_battle(
        &self,
        world_id: &str,
        request: StartBattle,
    ) -> Result<BattleStartInfo, WorldError> {
        let store = self.world(world_id)?;
        battle::start(world_id, store, self.clock(), &self.battles, request).await
    }

    pub(crate) fn battles(&self) -> &BattleRegistry {
        &self.battles
    }

    /// 종료 시작을 알린다: 열린 WebSocket 은 close 프레임을 보내고 끝난다.
    pub fn begin_shutdown(&self) {
        self.shutdown.send_replace(true);
    }

    pub(crate) fn shutdown_signal(&self) -> watch::Receiver<bool> {
        self.shutdown.subscribe()
    }

    pub(crate) fn clock(&self) -> Arc<dyn Clock> {
        Arc::clone(&self.clock)
    }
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

/// 전체 라우터: 도메인별 라우터를 합친다 (`/api` 접두 아래에도 같은 경로).
pub fn router(state: AppState) -> Router {
    let routes = Router::new()
        .merge(health::router())
        .merge(world::router().with_state(state.clone()))
        .merge(ws::router().with_state(state));
    // 클라이언트(Vite 프록시)는 `/api` 접두를 떼지 않고 보낸다: 같은 경로를 `/api` 아래에도 둔다.
    routes.clone().nest("/api", routes)
}

/// 서버를 띄우고 종료 신호(Ctrl-C, SIGTERM)까지 돈다.
///
/// # Errors
/// 월드 초기화, 바인드, 서버 실행 중 오류.
pub async fn run(config: Config) -> Result<(), Box<dyn Error>> {
    let start = static_world()?.start_time;
    let state = AppState::dev(Arc::new(ScaledClock::system(start, config.time_scale)))?;
    let shutdown = state.clone();
    let listener = TcpListener::bind(config.bind_addr).await?;
    tracing::info!(addr = %config.bind_addr, "world-engine 대기 중");
    axum::serve(listener, router(state))
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            shutdown.begin_shutdown();
        })
        .await?;
    Ok(())
}
