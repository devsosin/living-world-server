//! 진행 중인 이동 한 건: 꺾은선 경로 + 출발 시각. 노선 이동(`move_to_location`)도 한 구간짜리 경로라
//! 지점 이동(`move_to_point`)과 같은 코드(판정 지점, 취소, 진행률)로 다룬다.

use living_world_domain::character::Stamina;
use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::map::MapPoint;
use living_world_domain::time::{GameTime, Position};
use serde::{Deserialize, Serialize};

use super::pathing::{PathSample, TravelPath};
use super::timeline::ModeChange;

/// 이동의 종류. 위치 표현과 도착 처리가 다르다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TravelKind {
    /// 인접 장소로 도로를 따라 간다 (`Position::OnRoute`, 도착하면 `AtNode`).
    Route {
        route: RouteId,
        from: LocationId,
        to: LocationId,
    },
    /// 지도 위 지점으로 길찾기 경로를 따라 간다 (`Position::OnPath`, 도착하면 `AtPoint`).
    Free,
}

/// 진행 중인 이동. 엔진은 이것으로 작업 큐에 도착·조우 판정 시각을 등록한다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Travel {
    pub kind: TravelKind,
    /// 계산에 쓴 이동 수단을 담은 꺾은선 경로 (첫 점 = 출발, 끝 점 = 목적지).
    pub path: TravelPath,
    /// 출발 게임 시각. 경로 위 정지 뒤 재개한 이동은 "이미 간 만큼 당긴" 가상 출발 시각이다.
    pub departed_at: GameTime,
    /// 이동 수단이 바뀐 지점 (출발 후 초 오름차순). 첫 구간의 수단은 `path.mode`, 비어 있으면 처음부터 끝까지
    /// 그 수단이다. 스태미나가 바닥나 걷기로 돌아가는 자동 전환도 여기에 미리 계산해 담는다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mode_changes: Vec<ModeChange>,
    /// 출발 시점의 스태미나. 없으면 가득 찬 것으로 본다 (옛 저장분).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_stamina: Option<Stamina>,
    /// 달리기 스태미나 소모 배율 (%, 기본 100). 걷기 단련이 깎는다 (design/33): 출발·재개 때 캐릭터에서 정한다.
    #[serde(default = "full_run_drain", skip_serializing_if = "is_full_run_drain")]
    pub run_drain_percent: u32,
}

/// 달리기 소모를 깎지 않은 기준 배율 (%).
pub const FULL_RUN_DRAIN_PERCENT: u32 = 100;

fn full_run_drain() -> u32 {
    FULL_RUN_DRAIN_PERCENT
}

fn is_full_run_drain(percent: &u32) -> bool {
    *percent == FULL_RUN_DRAIN_PERCENT
}

impl Travel {
    /// 전체 소요 게임 초 (이동 수단 전환 반영).
    pub fn total_seconds(&self) -> u64 {
        self.timeline_total_seconds()
    }

    /// 도착 예정 게임 시각.
    pub fn arrives_at(&self) -> GameTime {
        GameTime(self.departed_at.0 + self.total_seconds())
    }

    /// 목적지 좌표.
    pub fn destination(&self) -> MapPoint {
        self.path.points[self.path.points.len() - 1]
    }

    /// 이동 중 `Character.position` 에 기록할 값.
    pub fn position(&self) -> Position {
        match &self.kind {
            TravelKind::Route { route, from, to } => Position::OnRoute {
                route: route.clone(),
                from: from.clone(),
                to: to.clone(),
                departed_at: self.departed_at,
            },
            TravelKind::Free => Position::OnPath {
                departed_at: self.departed_at,
                to: self.destination(),
            },
        }
    }

    /// `now` 시점의 경로 위 지점. 출발 전이면 출발점, 도착 시각 이후면 목적지.
    pub fn sample(&self, now: GameTime) -> PathSample {
        self.sample_elapsed(now.seconds_since(self.departed_at))
    }

    /// `now` 시점의 진행률 0.0(출발)..=1.0(도착). 이동 시간이 0 이면 1.
    pub fn fraction(&self, now: GameTime) -> f64 {
        let total = self.total_seconds();
        if total == 0 {
            return 1.0;
        }
        let work = self.work_at(now.seconds_since(self.departed_at));
        (work / self.path.total_seconds() as f64).clamp(0.0, 1.0)
    }
}
