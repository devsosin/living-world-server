//! 배회 개체 타입과 표시 단계 열거형 (정적 정의 + 최소 런타임 상태).

use serde::{Deserialize, Serialize};

use crate::ids::{FactionId, LocationId, MonsterSpeciesId, RouteId};
use crate::time::GameTime;

/// 배회 개체 번호 (주변 목록의 `rm_<번호>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RoamerId(pub u32);

/// 개체 종류. 정적 장소(마을·망루)는 개체가 아니라 `Location` 이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoamerKind {
    /// 몬스터 무리 (적대).
    MonsterGroup,
    /// 여행자·행상 (중립, 노선 왕복).
    Traveller,
    /// 상단 (중립, 도로 왕복).
    Caravan,
    /// 세력 순찰.
    Patrol,
}

impl RoamerKind {
    /// 노선을 오가는 종류인가 (아니면 장소 주변을 돈다).
    pub fn is_route_bound(self) -> bool {
        matches!(self, RoamerKind::Traveller | RoamerKind::Caravan)
    }
}

/// 개체가 묶인 곳.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RoamerAnchor {
    /// 장소 중심 반경 `radius_km` 안을 닫힌 경로로 돈다.
    Location {
        location: LocationId,
        radius_km: f64,
    },
    /// 노선 양 끝 사이를 왕복한다.
    Route { route: RouteId },
}

/// 규모.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoamerSize {
    One,
    Few,
    Many,
}

/// 태도.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Attitude {
    Hostile,
    Neutral,
    Friendly,
    /// 가까움 단계에서만 알 수 있다.
    Unknown,
}

/// 표시 단계: 가까움·먼 곳·흔적.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    Near,
    Far,
    Sign,
}

/// 직전 판정과 비교한 변화 추이.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trend {
    Approaching,
    Receding,
    Steady,
}

/// 배회 개체: 정적 정의 + 생존 상태(`respawn_at`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Roamer {
    pub id: RoamerId,
    pub kind: RoamerKind,
    pub anchor: RoamerAnchor,
    /// 이름 (예: "늑대 무리", "상단").
    pub name: String,
    /// 몬스터 무리의 종.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species: Option<MonsterSpeciesId>,
    pub size: RoamerSize,
    /// 가까움 단계에서 보이는 태도 (순찰은 통제 세력과 플레이어 관계에 따른다).
    pub attitude: Attitude,
    /// 소속 세력 (순찰).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faction: Option<FactionId>,
    /// 쓰러져 사라졌다면 재생 시각. 없으면 살아 있다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub respawn_at: Option<GameTime>,
}

impl Roamer {
    /// `now` 에 지도 위에 있는가 (재생 시각 전이면 없다).
    pub fn alive_at(&self, now: GameTime) -> bool {
        self.respawn_at.is_none_or(|at| now >= at)
    }
}
