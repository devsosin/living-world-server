//! 주변 상황 (D-010~D-012): 캐릭터 둘레의 굵은 범위에서 보이는 것을 말로 알려 주는 목록.
//!
//! 정확한 좌표는 주지 않는다 (방위·거리만). 서버가 보이지 않는 개체를 넣는 일은 없다.
//! **알 수 없는 열거형 값**(`kind`·`tier`·`size`·`attitude`·`bearing`·`trend`)은 클라이언트가
//! 그 항목을 무시하거나 `label` 만 보여 준다 (서버가 값을 추가해도 `PROTOCOL_VERSION` 은 오르지 않는다).

use living_world_domain::ids::LocationId;
use living_world_domain::time::GameTime;
use serde::{Deserialize, Serialize};

/// 주변 개체 ID (예: `"rm_12"`). 보이는 동안만 안정적이다.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NearbyId(pub String);

/// 개체 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NearbyKind {
    MonsterGroup,
    Traveller,
    Caravan,
    Patrol,
    Landmark,
    Sign,
}

/// 표시 단계: 가까움·먼 곳·흔적.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NearbyTier {
    Near,
    Far,
    Sign,
}

/// 규모.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NearbySize {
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
    Unknown,
}

/// 8방위.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bearing {
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
    Nw,
}

/// 직전 판정과 비교한 변화 추이.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trend {
    Approaching,
    Receding,
    Steady,
}

/// 주변 목록의 항목 하나.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NearbyEntry {
    pub id: NearbyId,
    pub kind: NearbyKind,
    pub tier: NearbyTier,
    /// 표시 이름. 먼 곳·흔적은 분류 이름("무리", "발자국")이다.
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<NearbySize>,
    pub attitude: Attitude,
    pub bearing: Bearing,
    /// 가까움은 0.5 km 단위, 그 밖은 1 km 단위로 반올림한 거리.
    pub distance_km: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trend: Option<Trend>,
    /// `landmark` 만: 해당 장소 ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location_id: Option<LocationId>,
}

/// 주변 목록 전체. 스냅샷 `nearby` 와 `nearby_updated` 페이로드가 같은 모양이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NearbyView {
    /// 지형·시간대를 반영한 유효 지각 반경 `R`.
    pub radius_km: f64,
    pub entries: Vec<NearbyEntry>,
    /// 계산 시각 (게임 초).
    pub as_of_seconds: GameTime,
}
