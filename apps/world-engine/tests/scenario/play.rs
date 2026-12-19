//! 시나리오 시험 도구: 가짜 시계 위의 월드 하나와 그것을 HTTP·이벤트·프레임으로 다루는 손.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::monster::EncounterEntry;
use living_world_domain::time::GameTime;
use living_world_protocol::{BattleFrame, BattleMessage};
use living_world_storage::{BattleRecordStore, WorldStorage};
use serde_json::{Value, json};
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::sleep;
use tokio::time::timeout;
use tower::ServiceExt;
use world_engine::AppState;
use world_engine::clock::{ManualTime, ScaledClock};
use world_engine::world::{BattleCast, CatalogDelivery};
use world_engine::world::{DEV_WORLD_ID, Persister, WorldState, playable_state};

const FRAME_WAIT: Duration = Duration::from_secs(2);
pub const BATTLE_REAL_MS: u64 = 30_000;
pub const START: u64 = 63_189_600;
pub const SCALE: f64 = 60.0;
pub const STEP_MS: u64 = 200;
const TRIP_LIMIT: usize = 40;
const BATTLE_STEPS: usize = 400;
const SETTLE_STEPS: usize = 10;
const WALK: [(f64, f64); 2] = [(30.0, 63.0), (30.0, 68.0)];

pub struct Play {
    app: AppState,
    router: Router,
    pub time: Arc<ManualTime>,
    pub events: Receiver<living_world_protocol::WorldEvent>,
    pub battle: Receiver<BattleCast>,
    pub event_log: Vec<Value>,
    pub frame_log: Vec<Value>,
    pub last_frame: Option<BattleFrame>,
    pub keys: u64,
}

impl Play {
    pub async fn new(seed: u64) -> Play {
        Play::with(seed, |_| {}).await
    }

    /// `new` 와 같고, 시작 전에 상태를 손본다 (던전 입구에 세우기 등).
    pub async fn with(seed: u64, prepare: impl FnOnce(&mut WorldState)) -> Play {
        Play::start(seed, prepare, None, None).await
    }

    /// `new` 와 같고, 전투 기록을 이 저장소에 쌓는다.
    pub async fn recording(seed: u64, records: Arc<dyn BattleRecordStore>) -> Play {
        Play::start(seed, |_| {}, None, Some(records)).await
    }

    /// `with` 와 같고, 월드가 저장소에 저장된다 (`restart` 로 다시 띄울 수 있다).
    pub async fn persisted(
        seed: u64,
        storage: Arc<dyn WorldStorage>,
        prepare: impl FnOnce(&mut WorldState),
    ) -> Play {
        Play::start(seed, prepare, Some(storage), None).await
    }

    async fn start(
        seed: u64,
        prepare: impl FnOnce(&mut WorldState),
        storage: Option<Arc<dyn WorldStorage>>,
        records: Option<Arc<dyn BattleRecordStore>>,
    ) -> Play {
        let mut state = playable_state(Some(seed)).unwrap();
        // 늑대만 나오는 월드, 어디서나 조우가 잘 난다.
        let wolf = MonsterSpeciesId::new("wolf");
        // 약한 늑대: 달아나기 전에 쓰러진다 (쓰러뜨려야 보상이 나온다).
        for species in state.catalog.species.iter_mut().filter(|s| s.id == wolf) {
            species.stats.max_hp = 30;
            species.base_capture_rate = 0.95;
            species.capture_resistance = 0.0;
        }
        for table in &mut state.catalog.tables {
            table.entries = vec![EncounterEntry {
                species: wolf.clone(),
                weight: 1,
            }];
        }
        state
            .map
            .routes
            .iter_mut()
            .for_each(|route| route.danger = 5);
        state
            .map
            .regions
            .iter_mut()
            .for_each(|region| region.danger = 5);
        prepare(&mut state);
        let time = Arc::new(ManualTime::new());
        let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), SCALE));
        let persister = storage.map(|storage| {
            let stored = state.event_marks();
            Persister::spawn(DEV_WORLD_ID.to_owned(), storage, clock.clone(), stored)
        });
        let app = AppState::playable_with(clock, state, persister);
        // 실제 기동(`boot::build_world`)처럼 월드를 만든 뒤에 기록 저장소를 바꿔 끼운다.
        let app = match records {
            Some(records) => app.with_records(records),
            None => app,
        };
        let sub = app
            .subscribe("dev", None, CatalogDelivery::Inline)
            .await
            .unwrap();
        Play {
            router: world_engine::router(app.clone()),
            app,
            time,
            events: sub.live,
            battle: sub.battle,
            event_log: Vec::new(),
            frame_log: Vec::new(),
            last_frame: None,
            keys: 0,
        }
    }

    /// 가짜 시간을 한 걸음 흘리고 쌓인 이벤트를 거둔다 (프레임은 `next_frame` 이 읽는다).
    pub async fn pass(&mut self) {
        self.time.advance_ms(STEP_MS);
        sleep(Duration::from_millis(STEP_MS)).await;
        while let Ok(event) = self.events.try_recv() {
            self.event_log.push(serde_json::to_value(event).unwrap());
        }
    }

    /// 다음 프레임을 기다린다 (프레임이 끊기면 `false`).
    pub async fn next_frame(&mut self) -> bool {
        loop {
            match timeout(FRAME_WAIT, self.battle.recv()).await {
                Ok(Ok(BattleCast {
                    message: BattleMessage::BattleFrame(frame),
                    ..
                })) => {
                    self.frame_log.push(serde_json::to_value(&frame).unwrap());
                    self.last_frame = Some(frame);
                    return true;
                }
                Ok(Ok(_) | Err(RecvError::Lagged(_))) => {}
                Ok(Err(RecvError::Closed)) | Err(_) => return false,
            }
        }
    }

    pub fn drain_events(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            self.event_log.push(serde_json::to_value(event).unwrap());
        }
    }

    pub fn count(&self, kind: &str) -> usize {
        self.event_log.iter().filter(|e| e["kind"] == kind).count()
    }

    pub fn last(&self, kind: &str) -> Value {
        self.event_log
            .iter()
            .rev()
            .find(|e| e["kind"] == kind)
            .cloned()
            .unwrap()
    }

    pub async fn call(&self, request: Request<Body>) -> (StatusCode, Value) {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    pub async fn snapshot(&self) -> Value {
        let request = Request::get("/worlds/dev/snapshot")
            .body(Body::empty())
            .unwrap();
        self.call(request).await.1
    }

    pub async fn post(&self, body: Value) -> (StatusCode, Value) {
        let request = Request::post("/worlds/dev/actions")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        self.call(request).await
    }

    /// 월드 행동 (최신 `state_version` 을 붙인다).
    pub async fn act(&mut self, mut body: Value) -> (StatusCode, Value) {
        self.keys += 1;
        body["expected_state_version"] = self.snapshot().await["state_version"].clone();
        body["idempotency_key"] = json!(format!("scenario-{}", self.keys));
        self.post(body).await
    }

    /// 전투 입력.
    pub async fn input(&mut self, body: Value) -> StatusCode {
        self.keys += 1;
        let battle_id = self.last("battle_started")["payload"]["battle_id"].clone();
        let mut body = body;
        body["battle_id"] = battle_id;
        body["idempotency_key"] = json!(format!("scenario-{}", self.keys));
        self.post(body).await.0
    }

    /// 조우가 전투로 이어질 때까지 두 지점을 오간다. 시작된 전투 수를 늘리고 멈춘다.
    pub async fn walk_into_battle(&mut self) {
        let before = self.count("battle_started");
        for trip in 0..TRIP_LIMIT {
            let (x, y) = WALK[trip % 2];
            // 시나리오는 전투마다 직접 이동을 다시 건다 (자동 재개는 따로 시험한다).
            let body = json!({"action_id": "move_to_point", "target": {"x": x, "y": y}, "continue_after_battle": false});
            let (status, reply) = self.act(body).await;
            assert_eq!(status, StatusCode::OK, "이동 {trip}: {reply}");
            for _ in 0..BATTLE_STEPS * 10 {
                self.pass().await;
                if self.count("battle_started") > before {
                    return;
                }
                if self.snapshot().await["movement"].is_null() {
                    // 멈췄다: 조우면 곧 전투가 시작되니 잠깐 기다려 본다.
                    for _ in 0..SETTLE_STEPS {
                        self.pass().await;
                    }
                    if self.count("battle_started") > before {
                        return;
                    }
                    break;
                }
            }
        }
        panic!("조우하지 못했다");
    }

    pub async fn finish_battle(&mut self) {
        while self.next_frame().await {}
        self.drain_events();
        assert!(self.count("battle_ended") > 0);
    }

    /// 입력으로 싸운다: 화염구 → 상대 쪽으로 다가가기 → 닿으면 테이밍.
    pub async fn fight_and_tame(&mut self) {
        let foe = self.last("battle_started")["payload"]["units"]
            .as_array()
            .unwrap()
            .iter()
            .find(|unit| unit["side"] == "hostile")
            .map(|unit| unit["id"].clone())
            .unwrap();
        let mut cast = false;
        while self.next_frame().await {
            // 밀린 프레임을 읽는 중이면 지금 틱과 어긋나니 입력하지 않는다 (재현성).
            if !self.battle.is_empty() {
                continue;
            }
            let Some(frame) = self.last_frame.clone() else {
                continue;
            };
            let Some(at) = frame
                .units
                .iter()
                .find(|u| json!(u.id) == foe)
                .map(|u| u.pos)
            else {
                continue;
            };
            if !cast {
                let skill =
                    json!({"action_id": "use_skill", "skill_id": "fireball", "target_id": foe});
                cast = self.input(skill).await == StatusCode::OK;
            }
            let go = json!({"action_id": "move_unit", "to": {"x": at[0], "y": at[1]}});
            self.input(go).await;
            self.input(json!({"action_id": "tame", "target_id": foe}))
                .await;
        }
        self.drain_events();
    }
}

impl Play {
    /// 저장을 모두 쓰고 끈 뒤, 같은 저장소와 같은 시간 출처로 월드를 다시 띄운다 (오프라인 시간 0).
    pub async fn restart(self, seed: u64, storage: &Arc<dyn WorldStorage>) -> Play {
        self.app.close_persistence().await;
        let time = self.time;
        let app = world_engine::persisted(Arc::clone(storage), time.clone(), SCALE, Some(seed))
            .await
            .unwrap();
        let sub = app
            .subscribe("dev", None, CatalogDelivery::Inline)
            .await
            .unwrap();
        Play {
            router: world_engine::router(app.clone()),
            app,
            time,
            events: sub.live,
            battle: sub.battle,
            event_log: Vec::new(),
            frame_log: Vec::new(),
            last_frame: None,
            keys: self.keys,
        }
    }
}
