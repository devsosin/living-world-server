//! 시나리오 손: 한 프로세스 안에서 엔진(바깥 스케줄러 모드) + scheduler-worker 제출 + ai-worker 구동을 이어
//! 가짜 시계 위에서 돌린다. 세 프로세스가 DB 큐로 이어지는 실서버와 같은 길이다 (큐는 메모리 저장소).
#![allow(clippy::unwrap_used, dead_code)]

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ai_worker::{
    ChiefMemory, DialogueMemory, Story, WorldMemory, propose_chiefs, propose_world,
    stage_new_events,
};
use axum::Router;
use axum::body::Body;
use axum::http::{Request, header};
use http_body_util::BodyExt;
use living_world_ai_client::{
    AiConfig, AiGateway, AiTelemetry, MockBehavior, MockLlm, build_client,
};
use living_world_domain::world::static_world;
use living_world_protocol::{AiMode, EventSeq};
use living_world_storage::{
    CharacterRegistry, CommandQueue, MemoryReviews, MemoryStorage, WorldStorage,
};
use llmapi::{LlmClient, RecordReplayClient, ReplayMode};
use scheduler_worker::{Config as SchedulerConfig, submit_tick};
use serde_json::{Value, json};
use tokio::time::sleep;
use tower::ServiceExt;
use world_engine::clock::ManualTime;
use world_engine::{AppState, CommandSource, Scheduler, persisted_using, router};

pub const SEED: u64 = 7;
/// 한 걸음의 실제 길이(초). ai-worker 의 확인 간격(5초)과 같다.
pub const STEP_REAL_SECS: u64 = 5;
const WORLD: &str = "dev";

/// 어떤 AI 로 돌리는가.
#[derive(Clone)]
pub enum Ai {
    Off,
    /// 결정적 모의 응답.
    Mock(MockBehavior),
    /// 모의 LLM 이 안쪽인 녹화 (이 폴더에 스냅샷을 남긴다).
    Record(PathBuf),
    /// 폴더의 스냅샷만 재생한다 (`build_client` 의 replay 모드 그대로).
    Replay(PathBuf),
}

pub struct Setup {
    pub ai: Ai,
    pub config: AiConfig,
    pub scale: f64,
    /// AI Chief 를 켠 세력.
    pub chiefs: Vec<String>,
}

impl Setup {
    pub fn new(ai: Ai) -> Setup {
        let mode = match &ai {
            Ai::Off => AiMode::Off,
            Ai::Mock(_) | Ai::Record(_) => AiMode::Mock,
            Ai::Replay(dir) => {
                let _ = dir;
                AiMode::Replay
            }
        };
        let replay_dir = match &ai {
            Ai::Replay(dir) => Some(dir.clone()),
            _ => None,
        };
        Setup {
            ai,
            config: AiConfig {
                mode,
                replay_dir,
                ..AiConfig::default()
            },
            scale: 1_000.0,
            chiefs: vec!["redfang_orcs".to_owned(), "arden_kingdom".to_owned()],
        }
    }
}

pub struct Rig {
    pub storage: Arc<MemoryStorage>,
    pub app: AppState,
    http: Router,
    pub time: Arc<ManualTime>,
    pub gateway: AiGateway,
    pub telemetry: AiTelemetry,
    chiefs: Vec<String>,
    chief_memory: ChiefMemory,
    world_memory: WorldMemory,
    dialogue: DialogueMemory,
    cursor: EventSeq,
    scheduler: SchedulerConfig,
    keys: u64,
    pub scale: f64,
}

impl Rig {
    pub async fn start(setup: Setup) -> Rig {
        let storage = Arc::new(MemoryStorage::new());
        let time = Arc::new(ManualTime::new());
        let world = static_world().unwrap();
        let npcs = world.npcs.clone();
        let scheduler = Scheduler::External(CommandSource {
            queue: Arc::clone(&storage) as Arc<dyn CommandQueue>,
            world_id: WORLD.to_owned(),
            consumer: "scenario-engine".to_owned(),
            reviews: Arc::new(MemoryReviews::new()),
        });
        let mut app = persisted_using(
            world,
            Arc::clone(&storage) as Arc<dyn WorldStorage>,
            time.clone(),
            setup.scale,
            Some(SEED),
            scheduler,
            false,
        )
        .await
        .unwrap();
        let telemetry = AiTelemetry::from_config(&setup.config);
        app.set_ai(telemetry.clone()).await.unwrap();
        app.set_admin_token(Some("scenario".to_owned()));
        if setup.config.mode != AiMode::Off {
            app.set_ai_chief(setup.chiefs.clone()).await.unwrap();
        }
        let client: Option<Arc<dyn LlmClient>> = match &setup.ai {
            Ai::Off => None,
            // 정상 응답은 실서버와 같은 길(계량 클라이언트)로, 장애 주입은 모의 LLM 을 곧장 쓴다.
            Ai::Mock(MockBehavior::Valid) => {
                build_client(&setup.config, |_| None, &telemetry).unwrap()
            }
            Ai::Mock(behavior) => Some(Arc::new(MockLlm::new(behavior.clone()))),
            Ai::Record(dir) => Some(Arc::new(RecordReplayClient::new(
                MockLlm::new(MockBehavior::Valid),
                dir.clone(),
                ReplayMode::Record,
            ))),
            Ai::Replay(_) => build_client(&setup.config, |_| None, &telemetry).unwrap(),
        };
        let gateway = AiGateway::new(client, setup.config.clone(), telemetry.clone());
        let scheduler_config = SchedulerConfig::from_lookup(|key| match key {
            "DATABASE_URL" => Some("postgres://unused".to_owned()),
            "SCHEDULER_TICK_MS" => Some("1000".to_owned()),
            _ => None,
        })
        .unwrap();
        Rig {
            http: router(app.clone()),
            app,
            storage,
            time,
            gateway,
            telemetry,
            chiefs: setup.chiefs,
            chief_memory: ChiefMemory::default(),
            world_memory: WorldMemory::default(),
            dialogue: DialogueMemory::new(npcs),
            cursor: EventSeq(0),
            scheduler: scheduler_config,
            keys: 0,
            scale: setup.scale,
        }
    }

    /// 실제 시간을 `real_secs` 초 흘린다: 걸음마다 scheduler-worker 가 `settle_due` 를 넣고, 엔진이 처리하고,
    /// ai-worker 가 한 번 훑는다. (AI 호출 횟수는 걸음 수가 아니라 계층 하한이 정한다.)
    pub async fn run_real(&mut self, real_secs: u64) {
        for _ in 0..real_secs.div_ceil(STEP_REAL_SECS) {
            self.step().await;
        }
    }

    pub async fn run_game_days(&mut self, days: u64) {
        let real = days * 86_400 * 1_000 / (self.scale as u64 * 1_000);
        self.run_real(real).await;
    }

    pub async fn step(&mut self) {
        self.time.advance_seconds(STEP_REAL_SECS);
        let now = self.now_ms();
        submit_tick(self.storage.as_ref(), &self.scheduler, now)
            .await
            .unwrap();
        settle_wait().await;
        self.ai_pass(now).await;
        settle_wait().await;
    }

    /// ai-worker 의 한 번 훑기 (`run.rs` 의 `drive` 루프 한 바퀴와 같은 순서).
    pub async fn ai_pass(&mut self, now: u64) {
        // 이야기 흐름은 기본 캐릭터의 기록이다 (저장된 캐릭터가 아직 없으면 쉰다).
        if let Some(character) = self.primary().await
            && let Ok(pass) = stage_new_events(
                &self.gateway,
                self.storage.as_ref(),
                self.storage.as_ref(),
                Story {
                    world_id: WORLD,
                    character,
                },
                self.cursor,
                &mut self.dialogue,
                now,
            )
            .await
        {
            self.cursor = pass.cursor;
        }
        let _ = propose_chiefs(
            &self.gateway,
            self.storage.as_ref(),
            self.storage.as_ref(),
            WORLD,
            &self.chiefs,
            &mut self.chief_memory,
            now,
        )
        .await;
        let _ = propose_world(
            &self.gateway,
            self.storage.as_ref(),
            self.storage.as_ref(),
            WORLD,
            &mut self.world_memory,
            now,
        )
        .await;
    }

    pub fn now_ms(&self) -> u64 {
        use world_engine::clock::RealTime;
        self.time.unix_ms()
    }

    /// 월드의 기본 캐릭터 (이야기 흐름의 주인).
    async fn primary(&self) -> Option<u64> {
        self.storage.primary_character(WORLD).await.unwrap()
    }

    /// 지금까지 저장된 이벤트 전부 (JSON).
    pub async fn events(&self) -> Vec<Value> {
        let primary = self.primary().await.expect("저장된 캐릭터");
        self.storage
            .events_after(WORLD, primary, EventSeq(0), 100_000)
            .await
            .unwrap()
            .iter()
            .map(|event| serde_json::to_value(event).unwrap())
            .collect()
    }

    pub async fn kinds(&self) -> Vec<String> {
        self.events()
            .await
            .iter()
            .map(|event| event["kind"].as_str().unwrap_or_default().to_owned())
            .collect()
    }

    pub async fn count(&self, kind: &str) -> usize {
        self.kinds().await.iter().filter(|k| *k == kind).count()
    }

    pub async fn get(&self, path: &str) -> Value {
        let response = self
            .http
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    }

    pub async fn snapshot(&self) -> Value {
        self.get("/worlds/dev/snapshot").await
    }

    /// 월드 행동 (최신 `state_version`·새 멱등 키를 붙인다).
    pub async fn act(&mut self, mut body: Value) -> (u16, Value) {
        self.keys += 1;
        body["expected_state_version"] = self.snapshot().await["state_version"].clone();
        body["idempotency_key"] = json!(format!("scenario-{}", self.keys));
        let request = Request::post("/worlds/dev/actions")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.http.clone().oneshot(request).await.unwrap();
        let status = response.status().as_u16();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// 이 걸음에서 엔진이 맞이한 서술: `staging_updated` 로 입혀진 이벤트 번호들.
    pub async fn staged_seqs(&self) -> HashSet<u64> {
        self.events()
            .await
            .iter()
            .filter(|event| event["kind"] == "staging_updated")
            .filter_map(|event| event["payload"]["event_seq"].as_u64())
            .collect()
    }
}

impl Rig {
    /// 엔진이 기록한 제안 판정 (`GET /api/ai/proposals`, 관리자 토큰).
    pub async fn proposals(&self) -> Vec<Value> {
        let request = Request::get("/api/ai/proposals")
            .header(header::AUTHORIZATION, "Bearer scenario")
            .body(Body::empty())
            .unwrap();
        let response = self.http.clone().oneshot(request).await.unwrap();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let view: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        view["recent"].as_array().cloned().unwrap_or_default()
    }
}

/// 가상 시간을 조금 흘려 엔진·퍼시스터 태스크가 일하게 한다.
pub async fn settle_wait() {
    sleep(Duration::from_millis(500)).await;
}
