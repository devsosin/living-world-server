//! 이동 시험 공통 도구: 수동 시계 위의 월드 하나.

use std::sync::Arc;

use living_world_domain::ids::LocationId;
use living_world_domain::time::{GameTime, Position};
use living_world_domain::unit::UnitRarity;
use living_world_protocol::{
    ActionId, ActionRequest, EventBody, EventSeq, IdempotencyKey, StateVersion,
};
use living_world_rules::army::roll_hire;
use living_world_rules::random::SeededRandom;

use crate::clock::{Clock, ManualTime, ScaledClock};
use crate::world::errors::WorldError;
use crate::world::repository::{WorldStore, builtin_state};
use crate::world::usecase::{act, settle};

pub(super) const START: u64 = 63_189_600;

pub(super) struct Fixture {
    pub(super) store: WorldStore,
    pub(super) clock: Arc<ScaledClock>,
    pub(super) time: Arc<ManualTime>,
}

impl Fixture {
    pub(super) async fn act(&self, request: ActionRequest) -> Result<(), WorldError> {
        act(&self.store, self.clock.clone(), request)
            .await
            .map(drop)
    }

    pub(super) async fn settle(&self) {
        settle(&self.store, self.clock.clone()).await.unwrap();
    }

    pub(super) async fn position(&self) -> Position {
        self.store
            .run(|state| state.character.position.clone())
            .await
            .unwrap()
    }

    /// 활성 캐릭터의 개인 시간을 지금부터 멈춘다 (전투 시작과 같다): 그 캐릭터.
    pub(super) async fn hold_time(&self) -> u64 {
        let clock = self.clock.clone();
        self.store
            .run(move |state| {
                let (me, now) = (state.roster.active(), clock.now().game_time);
                state.jobs.hold(me, now);
                me
            })
            .await
            .unwrap()
    }

    /// `hold_time` 으로 멈춘 개인 시간을 다시 흐르게 한다 (전투 끝과 같다).
    pub(super) async fn release_time(&self, me: u64) {
        let clock = self.clock.clone();
        self.store
            .run(move |state| state.jobs.release(me, clock.now().game_time))
            .await
            .unwrap();
    }

    pub(super) async fn version(&self) -> StateVersion {
        self.store.run(|state| state.state_version).await.unwrap()
    }

    pub(super) async fn kinds(&self) -> Vec<&'static str> {
        let events = self
            .store
            .run(|state| state.events.since(EventSeq(0)))
            .await
            .unwrap();
        // 서술(`narration`)은 상태 변경이 아니라 따로 시험한다 (`travel`).
        events
            .iter()
            .filter(|event| !matches!(event.body, EventBody::Narration(_)))
            .map(|event| match event.body {
                EventBody::MoveStarted { .. } => "started",
                EventBody::MoveCompleted { .. } => "completed",
                EventBody::MoveCancelled { .. } => "cancelled",
                EventBody::EncounterStarted { .. } => "encounter",
                _ => "other",
            })
            .collect()
    }

    /// 조우 확정(경로 위험도 10) 또는 도착지 조우 테이블 제거. 확정 쪽은 이동을 10분으로 줄여
    /// 도착 시점의 한 번 판정이 곧 그 판정이 되게 한다.
    pub(super) async fn set_encounter(&self, certain: bool) {
        if certain {
            self.set_route(10, 10).await;
        } else {
            self.store
                .run(|state| {
                    for place in &mut state.map.locations {
                        place.encounter_table = None;
                    }
                })
                .await
                .unwrap();
        }
    }

    /// gate - north_forest 경로의 위험도와 소요 분을 바꾼다 (좌표가 거리의 기준이라 숲을 옮긴다:
    /// 걸어서 도로 4 km/h = 15 분당 1 km).
    pub(super) async fn set_route(&self, danger: u8, minutes: u32) {
        self.store
            .run(move |state| {
                let route = &mut state.map.routes[0];
                assert_eq!(route.id.0, "gate_north_forest");
                route.danger = danger;
                let gate = state.map.location(&LocationId::new("gate")).unwrap().point;
                let forest = state
                    .map
                    .locations
                    .iter_mut()
                    .find(|l| l.id.0 == "north_forest")
                    .unwrap();
                forest.point.y = gate.y - f64::from(minutes) / 15.0;
            })
            .await
            .unwrap();
    }
}

impl Fixture {
    /// 다음 고용의 희귀도가 `rarity` 가 되게 월드 난수를 맞춘다 (월드 시드 난수에서 굴리므로 결정론이다).
    pub(super) async fn next_hire_is(&self, rarity: UnitRarity) {
        self.store
            .run(move |state| {
                state.rng = (0..)
                    .map(SeededRandom::new)
                    .find(|rng| {
                        roll_hire(&mut SeededRandom::from_state(rng.state())).rarity == rarity
                    })
                    .unwrap();
            })
            .await
            .unwrap();
    }
}

pub(super) fn request(
    action: ActionId,
    target: Option<&str>,
    version: u64,
    key: &str,
) -> ActionRequest {
    ActionRequest {
        action_id: action,
        target_id: target.map(Into::into),
        replace_target_id: None,
        target: None,
        mode: None,
        kind: None,
        amount: None,
        continue_after_battle: None,
        ready: None,
        slot: None,
        count: None,
        choice: None,
        filter: None,
        formation: None,
        skills: None,
        choice_id: None,
        expected_state_version: StateVersion(version),
        idempotency_key: IdempotencyKey(key.into()),
    }
}

pub(super) fn fixture() -> Fixture {
    fixture_at_scale(6.0)
}

/// 시간 배율을 정한 시험 월드 (8702 의 3000배속 같은 높은 배율을 시험한다).
pub(super) fn fixture_at_scale(time_scale: f64) -> Fixture {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), time_scale));
    // 실제 지도의 성문-숲은 10 km(2.5 시간)다. 시험은 30 분(2 km)으로 줄여 쓴다.
    let mut state = builtin_state().unwrap();
    state.map.locations[1].point.y = 68.0;
    // 기존 시험은 체인 첫 지점이 처음부터 보이는 것을 전제한다: 자동 발견(D-098)으로 이미 드러난 상태로 시작한다.
    for trail in state.catalog.trails.clone() {
        state.character.exploration.entry_mut(&trail.id).exposed = true;
    }
    Fixture {
        store: WorldStore::spawn(state),
        clock,
        time,
    }
}

pub(super) fn go(target: &str, version: u64, key: &str) -> ActionRequest {
    request(ActionId::MoveToLocation, Some(target), version, key)
}
