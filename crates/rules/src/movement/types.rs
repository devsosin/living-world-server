//! 이동 계획·진행 결과 타입.

use living_world_domain::ids::{EncounterTableId, LocationId, RouteId};
use living_world_domain::map::MapPoint;
use living_world_domain::time::{GameTime, Position, SECONDS_PER_MINUTE};

/// 한 경로 위의 이동 계획. 엔진은 이것으로 작업 큐에 완료 예정 시각을 등록한다.
#[derive(Debug, Clone, PartialEq)]
pub struct MovePlan {
    pub route: RouteId,
    pub from: LocationId,
    pub to: LocationId,
    pub departed_at: GameTime,
    /// 완료 예정 게임 시각.
    pub arrives_at: GameTime,
    /// 소요 게임 분.
    pub duration_minutes: u32,
    /// 지도 표시 보간용 양 끝 좌표.
    pub from_point: MapPoint,
    pub to_point: MapPoint,
    /// 조우 판정 입력: 경로 위험도(`Route::danger`)와 도착지 조우 테이블 (테이블이 없으면 조우 없음).
    pub danger: u8,
    pub arrival_encounter_table: Option<EncounterTableId>,
}

impl MovePlan {
    /// 이동 중 `Character.position` 에 기록할 값.
    pub fn position(&self) -> Position {
        Position::OnRoute {
            route: self.route.clone(),
            from: self.from.clone(),
            to: self.to.clone(),
            departed_at: self.departed_at,
        }
    }

    /// 소요 게임 초.
    pub(super) fn duration_seconds(&self) -> u64 {
        u64::from(self.duration_minutes) * SECONDS_PER_MINUTE
    }
}

/// 경로 위 진행 지점.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoutePoint {
    /// 진행률 0.0(출발)..=1.0(도착).
    pub fraction: f64,
    /// 지도 표시 좌표.
    pub point: MapPoint,
    /// 도착 시각에 닿았는지.
    pub arrived: bool,
}

/// `cancel_move` 결과: 경로 위 현재 보간 지점에서 멈춘다 (open-questions 54 기본값).
#[derive(Debug, Clone, PartialEq)]
pub struct CancelOutcome {
    pub route: RouteId,
    pub from: LocationId,
    pub to: LocationId,
    /// 출발 이후 흐른 게임 초.
    pub elapsed_seconds: u64,
    pub stopped: RoutePoint,
}

impl CancelOutcome {
    /// 취소 뒤 `Character.position` 에 기록할 값: 경로 위 정지 지점.
    pub fn position(&self) -> Position {
        Position::StoppedOnRoute {
            route: self.route.clone(),
            from: self.from.clone(),
            to: self.to.clone(),
            traveled_seconds: self.elapsed_seconds,
        }
    }
}
