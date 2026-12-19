//! 앱 조립: 공유 상태, 라우터, 서버 기동과 종료 신호.

use std::collections::HashMap;
use std::error::Error;
use std::future::pending;
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};

use axum::Router;
use living_world_ai_client::AiTelemetry;
use living_world_domain::ids::FactionId;
use living_world_domain::world::WorldError as StaticWorldError;
use living_world_protocol::{BattleMessage, BattleStartInfo, EventSeq};
use living_world_storage::{
    AccountStore, AiUsageStore, AiWorkerStatusStore, BattleRecordStore, CharacterRegistry,
    ChatStore, MemoryAiUsage, MemoryAiWorkerStatus, MemoryBattleRecords, MemoryReviews,
    MemoryStorage, OpsStore, ProposalReviewStore,
};
use tokio::net::TcpListener;
use tokio::signal;
use tokio::sync::watch;

use crate::admin;
use crate::ai;
use crate::auth::{self, Accounts, ClientIpSource};
use crate::battle::{self, BattleRegistry, StartBattle};
use crate::boot;
use crate::catalog_bundle;
use crate::clock::Clock;
use crate::config::Config;
use crate::health;
use crate::profile;
use crate::world::{
    self, CatalogDelivery, DEV_WORLD_ID, Persister, Player, Scheduler, Seat, SessionResolver,
    SignupPolicy, Subscription, WorldError, WorldState, WorldStore, builtin_state, playable_state,
};
use crate::ws;

/// 핸들러가 공유하는 상태: 월드 손잡이 표와 시계.
#[derive(Debug, Clone)]
pub struct AppState {
    worlds: Arc<HashMap<String, WorldStore>>,
    clock: Arc<dyn Clock>,
    battles: BattleRegistry,
    shutdown: Arc<watch::Sender<bool>>,
    persister: Option<Persister>,
    ai: AiTelemetry,
    /// 조우 시작 태스크가 `AppState` 복제본을 먼저 쥐므로, 저장소를 나중에 바꿔도 모두가 같은 자리를 보도록 공유한다.
    records: Arc<RwLock<Arc<dyn BattleRecordStore>>>,
    ai_usage: Arc<dyn AiUsageStore>,
    ai_worker_status: Arc<dyn AiWorkerStatusStore>,
    reviews: Arc<dyn ProposalReviewStore>,
    /// 캐릭터 소유 장부 (영속 모드는 PostgreSQL). `/admin/accounts/{id}/claim-character` 가 쓴다.
    characters: Arc<dyn CharacterRegistry>,
    /// 채팅 차단·신고·음소거 저장소 (영속 모드는 PostgreSQL). 차단·음소거는 시작 때 월드로 읽어 오고(`sync_chat`), 바뀔 때마다 둘 다 쓴다.
    chat: Arc<dyn ChatStore>,
    /// 운영 도구 저장소 (영속 모드는 PostgreSQL): 감사 기록·이벤트 로그 조회와 일시정지 상태. `/admin/world/*`·`/admin/audit`·`/admin/logs` 가 쓴다.
    ops: Arc<dyn OpsStore>,
    admin_token: Option<Arc<str>>,
    /// 요청 헤더 → 요청자 (로그인 방식이 정해지기 전에는 세션 없는 단일 플레이어 계약).
    sessions: Arc<dyn SessionResolver>,
    /// 계정 서비스: `/auth/*` 와 `sessions` 의 기본 구현.
    accounts: Accounts,
}

impl AppState {
    /// 월드 표와 시계로 만든다.
    pub fn new(worlds: HashMap<String, WorldStore>, clock: Arc<dyn Clock>) -> AppState {
        let accounts = Accounts::new(
            Arc::new(MemoryStorage::new()),
            Arc::clone(&clock),
            ClientIpSource::default(),
        );
        AppState {
            worlds: Arc::new(worlds),
            clock,
            battles: BattleRegistry::new(),
            shutdown: Arc::new(watch::channel(false).0),
            persister: None,
            ai: AiTelemetry::default(),
            records: Arc::new(RwLock::new(Arc::new(MemoryBattleRecords::new()))),
            ai_usage: Arc::new(MemoryAiUsage::new()),
            ai_worker_status: Arc::new(MemoryAiWorkerStatus::new()),
            reviews: Arc::new(MemoryReviews::new()),
            characters: Arc::new(MemoryStorage::new()),
            chat: Arc::new(MemoryStorage::new()),
            ops: Arc::new(MemoryStorage::new()),
            admin_token: None,
            sessions: Arc::new(accounts.clone()),
            accounts,
        }
    }

    /// 계정·세션 장부를 바꾼다 (영속 모드는 PostgreSQL). 세션 해석도 이 장부를 따른다.
    pub fn with_accounts(
        mut self,
        store: Arc<dyn AccountStore>,
        ip_source: ClientIpSource,
    ) -> AppState {
        self.accounts = Accounts::new(store, Arc::clone(&self.clock), ip_source);
        self.sessions = Arc::new(self.accounts.clone());
        self
    }

    pub(crate) fn accounts(&self) -> &Accounts {
        &self.accounts
    }

    /// 세션 해석만 바꾼다 (시험이 끼운다).
    pub fn with_sessions(mut self, sessions: Arc<dyn SessionResolver>) -> AppState {
        self.sessions = sessions;
        self
    }

    pub(crate) fn sessions(&self) -> &dyn SessionResolver {
        self.sessions.as_ref()
    }

    /// 다시 보기 기록 저장소를 바꾼다 (영속 모드는 PostgreSQL).
    pub fn with_records(self, records: Arc<dyn BattleRecordStore>) -> AppState {
        *self
            .records
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = records;
        self
    }

    /// AI 사용량 저장소를 바꾼다 (영속 모드는 PostgreSQL): `GET /api/ai/status`·`/api/ai/usage` 가 읽는다.
    pub fn with_ai_usage(mut self, ai_usage: Arc<dyn AiUsageStore>) -> AppState {
        self.ai_usage = ai_usage;
        self
    }

    pub(crate) fn ai_usage(&self) -> &Arc<dyn AiUsageStore> {
        &self.ai_usage
    }

    /// ai-worker 상태 보고 저장소를 바꾼다 (영속 모드는 PostgreSQL): `GET /api/ai/status` 가 워커 값을 합친다 (SRV-345).
    pub fn with_ai_worker_status(mut self, store: Arc<dyn AiWorkerStatusStore>) -> AppState {
        self.ai_worker_status = store;
        self
    }

    pub(crate) fn ai_worker_status(&self) -> &Arc<dyn AiWorkerStatusStore> {
        &self.ai_worker_status
    }

    /// AI 제안 검토 큐 저장소를 바꾼다 (영속 모드는 PostgreSQL): `/admin/proposals*` 가 읽고 쓴다 (SRV-179).
    pub fn with_reviews(mut self, store: Arc<dyn ProposalReviewStore>) -> AppState {
        self.reviews = store;
        self
    }

    pub(crate) fn reviews(&self) -> &Arc<dyn ProposalReviewStore> {
        &self.reviews
    }

    /// 캐릭터 소유 장부를 바꾼다 (영속 모드는 PostgreSQL).
    pub fn with_characters(mut self, registry: Arc<dyn CharacterRegistry>) -> AppState {
        self.characters = registry;
        self
    }

    pub(crate) fn characters(&self) -> &Arc<dyn CharacterRegistry> {
        &self.characters
    }

    /// 채팅 저장소를 바꾼다 (영속 모드는 PostgreSQL).
    pub fn with_chat_store(mut self, store: Arc<dyn ChatStore>) -> AppState {
        self.chat = store;
        self
    }

    pub(crate) fn chat_store(&self) -> &Arc<dyn ChatStore> {
        &self.chat
    }

    /// 운영 도구 저장소를 바꾼다 (영속 모드는 PostgreSQL).
    pub fn with_ops_store(mut self, store: Arc<dyn OpsStore>) -> AppState {
        self.ops = store;
        self
    }

    pub(crate) fn ops(&self) -> &Arc<dyn OpsStore> {
        &self.ops
    }

    /// 관리자 토큰 (`WORLD_ADMIN_TOKEN`, D-194). 있으면 `/admin/*` 가 켜지고 읽기 경로(`/api/ai/usage`·`/api/ai/proposals`)도 이 토큰을 요구한다. 없으면 `/admin/*` 는 없고(404) 읽기 경로는 루프백 접속만 허용한다.
    pub fn set_admin_token(&mut self, token: Option<String>) {
        self.admin_token = token.map(Arc::from);
    }

    pub(crate) fn admin_token(&self) -> Option<&str> {
        self.admin_token.as_deref()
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

    /// 조우가 전투로 이어지는 내장 월드 하나(`dev`)로 시작하는 상태. `seed` 가 있으면 조우·전투 난수가 그 시드를 따른다
    /// (tokio 런타임 안에서 부른다). 조우가 생기면 전투가 자동으로 시작되고 결과가 월드에 반영된다.
    ///
    /// # Errors
    /// 내장 월드 데이터가 깨졌을 때 `StaticWorldError`.
    pub fn playable(
        clock: Arc<dyn Clock>,
        seed: Option<u64>,
    ) -> Result<AppState, StaticWorldError> {
        Ok(AppState::playable_from(clock, playable_state(seed)?))
    }

    /// 만들어 둔 월드 상태(`playable_state` 로 만들어 고친 것)로 시작한다. `engage` 가 켜져 있으면 조우가 전투로 이어진다
    /// (tokio 런타임 안에서 부른다).
    pub fn playable_from(clock: Arc<dyn Clock>, state: WorldState) -> AppState {
        AppState::playable_with(clock, state, None)
    }

    /// `playable_from` 에 영속 손잡이를 더한다: 월드 액터가 작업마다 이벤트·상태를 저장소에 보낸다.
    pub fn playable_with(
        clock: Arc<dyn Clock>,
        state: WorldState,
        persister: Option<Persister>,
    ) -> AppState {
        AppState::playable_scheduled(clock, state, persister, Scheduler::InProcess)
    }

    /// `playable_with` 에 스케줄러 종류를 고른다: 엔진 안 태스크(기본) 또는 바깥 scheduler-worker 의 명령 큐.
    pub fn playable_scheduled(
        clock: Arc<dyn Clock>,
        mut state: WorldState,
        persister: Option<Persister>,
        scheduler: Scheduler,
    ) -> AppState {
        // 접속 판정은 운영 경로에서만 켠다: 직접 만든 시험·헤드리스 월드는 늘 접속 중이다.
        state.signal = world::ClientSignal::tracked(Arc::clone(&clock));
        let engage = state.engage.clone();
        let store = WorldStore::spawn_with(state, persister.clone());
        world::start_scheduler(scheduler, store.clone(), Arc::clone(&clock));
        world::spawn_party_ticker(store.clone(), Arc::clone(&clock));
        let worlds = HashMap::from([(DEV_WORLD_ID.to_owned(), store.clone())]);
        let mut app = AppState::new(worlds, clock);
        app.battles = BattleRegistry::tracking_presence();
        app.persister = persister;
        if let Some(notify) = engage {
            world::spawn_launcher(app.clone(), DEV_WORLD_ID.to_owned(), store, notify);
        }
        app
    }

    /// 월드의 이벤트·전투 메시지를 구독한다 (`resume_from` 이후 이벤트 재전송 또는 스냅샷으로 시작).
    ///
    /// # Errors
    /// 월드가 없거나 액터가 멈췄을 때 `WorldError`.
    pub async fn subscribe(
        &self,
        world_id: &str,
        resume_from: Option<EventSeq>,
        delivery: CatalogDelivery,
    ) -> Result<Subscription, WorldError> {
        self.subscribe_as(world_id, &Player::legacy(), resume_from, delivery)
            .await
    }

    /// `subscribe` 와 같되 요청자의 캐릭터를 따른다 (소유 검사를 거친다).
    ///
    /// # Errors
    /// 월드가 없거나 액터가 멈췄거나 남의 캐릭터일 때 `WorldError`.
    pub async fn subscribe_as(
        &self,
        world_id: &str,
        player: &Player,
        resume_from: Option<EventSeq>,
        delivery: CatalogDelivery,
    ) -> Result<Subscription, WorldError> {
        world::subscribe(
            Seat::new(self.world(world_id)?, player),
            self.clock(),
            resume_from,
            delivery,
        )
        .await
    }

    /// 저장소의 캐릭터 소유 장부를 월드의 소유 검사에 반영한다 (시작 조립이 월드를 만든 직후, 이후 소유가 바뀌면 다시).
    ///
    /// # Errors
    /// 저장소 오류이거나 월드 액터가 멈췄을 때.
    pub async fn sync_owners(&self) -> Result<(), Box<dyn Error>> {
        let owners = self.characters.characters(DEV_WORLD_ID).await?;
        self.world(DEV_WORLD_ID)?
            .run(move |state| {
                for record in owners {
                    state.roster.set_owner(record.character_id, record.owner);
                }
            })
            .await?;
        Ok(())
    }

    /// 저장소의 차단·음소거를 월드의 채팅 장부에 읽어 온다 (시작 조립이 월드를 만든 직후 한 번).
    ///
    /// # Errors
    /// 저장소 오류이거나 월드 액터가 멈췄을 때.
    pub async fn sync_chat(&self) -> Result<(), Box<dyn Error>> {
        let blocks = self.chat.chat_blocks(DEV_WORLD_ID).await?;
        let mutes = self.chat.chat_mutes(DEV_WORLD_ID).await?;
        self.world(DEV_WORLD_ID)?
            .run(move |state| state.chat.restore(blocks, mutes))
            .await?;
        Ok(())
    }

    /// AI 설정대로 계측 손잡이를 바꿔 끼운다: 스냅샷 `ai` 와 `GET /api/ai/status` 가 같은 값을 본다
    /// (tokio 런타임 안에서 부른다). 시작 조립이 월드를 만든 직후 한 번 부른다.
    ///
    /// # Errors
    /// 월드가 없거나 액터가 멈췄을 때 `WorldError`.
    pub async fn set_ai(&mut self, ai: AiTelemetry) -> Result<(), WorldError> {
        let handle = ai.clone();
        self.world(DEV_WORLD_ID)?
            .run(move |state| state.ai = handle)
            .await?;
        self.ai = ai;
        Ok(())
    }

    /// AI Chief 를 켠 세력을 정한다 (D-107, 기본 없음). 시작 조립이 월드를 만든 직후 한 번 부른다. 모르는 세력 ID 는 무시한다.
    ///
    /// # Errors
    /// 월드가 없거나 액터가 멈췄을 때 `WorldError`.
    pub async fn set_ai_chief(&self, factions: Vec<String>) -> Result<(), WorldError> {
        self.world(DEV_WORLD_ID)?
            .run(move |state| {
                let known: Vec<FactionId> = state
                    .politics
                    .factions
                    .iter()
                    .map(|faction| faction.id.clone())
                    .filter(|id| factions.contains(&id.0))
                    .collect();
                state.politics.ai_chief = known;
            })
            .await
    }

    /// 가입 정원·스위치를 정한다 (D-184). 시작 조립이 월드를 만든 직후 한 번 부른다.
    ///
    /// # Errors
    /// 월드가 없거나 액터가 멈췄을 때 `WorldError`.
    pub async fn set_signup(&self, policy: SignupPolicy) -> Result<(), WorldError> {
        self.world(DEV_WORLD_ID)?
            .run(move |state| state.roster.set_signup(policy))
            .await
    }

    pub(crate) fn ai(&self) -> &AiTelemetry {
        &self.ai
    }

    /// 월드 손잡이. 월드 요청마다 부르므로 클라이언트 신호(접속 표식)도 여기서 남긴다.
    pub(crate) fn world(&self, id: &str) -> Result<&WorldStore, WorldError> {
        let store = self
            .worlds
            .get(id)
            .ok_or_else(|| WorldError::NotFound(id.to_owned()))?;
        store.touch();
        Ok(store)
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
        battle::start(
            world_id,
            store,
            self.clock(),
            &self.battles,
            self.records(),
            request,
        )
        .await
    }

    pub(crate) fn records(&self) -> Arc<dyn BattleRecordStore> {
        Arc::clone(
            &self
                .records
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    pub(crate) fn battles(&self) -> &BattleRegistry {
        &self.battles
    }

    /// 종료 시작을 알린다: 열린 WebSocket 은 close 프레임을 보내고 끝난다.
    pub fn begin_shutdown(&self) {
        self.shutdown.send_replace(true);
    }

    /// 저장 대기 중인 것을 모두 쓰고 저장 태스크를 끝낸다 (영속 모드가 아니면 아무것도 하지 않는다).
    pub async fn close_persistence(&self) {
        if let Some(persister) = &self.persister {
            persister.close().await;
        }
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

/// 서버를 띄우고 종료 신호(Ctrl-C, SIGTERM)까지 돈다.
///
/// # Errors
/// 월드 초기화, 바인드, 서버 실행 중 오류.
pub async fn run(config: Config) -> Result<(), Box<dyn Error>> {
    let state = boot::build(&config).await?;
    let shutdown = state.clone();
    let closing = state.clone();
    let listener = TcpListener::bind(config.bind_addr).await?;
    tracing::info!(addr = %config.bind_addr, "world-engine 대기 중");
    axum::serve(
        listener,
        router(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        shutdown_signal().await;
        shutdown.begin_shutdown();
    })
    .await?;
    closing.close_persistence().await;
    Ok(())
}

/// 전체 라우터: 도메인별 라우터를 합친다 (`/api` 접두 아래에도 같은 경로).
pub fn router(state: AppState) -> Router {
    let routes = Router::new()
        .merge(admin::router(&state))
        .merge(auth::router().with_state(state.clone()))
        .merge(profile::router().with_state(state.clone()))
        .merge(health::router())
        .merge(catalog_bundle::router().with_state(state.clone()))
        .merge(ai::router().with_state(state.clone()))
        .merge(battle::router().with_state(state.clone()))
        .merge(world::router().with_state(state.clone()))
        .merge(ws::router().with_state(state));
    // 클라이언트(Vite 프록시)는 `/api` 접두를 떼지 않고 보낸다: 같은 경로를 `/api` 아래에도 둔다.
    routes.clone().nest("/api", routes)
}
