//! 주변 상황 (D-010~D-012): 캐릭터 둘레의 굵은 범위에서 보이는 것을 말로 알려 주는 목록.
//!
//! 정확한 좌표는 주지 않는다 (방위·거리만). 서버가 보이지 않는 개체를 넣는 일은 없다.
//! **알 수 없는 열거형 값**(`kind`·`tier`·`size`·`attitude`·`bearing`·`trend`)은 클라이언트가
//! 그 항목을 무시하거나 `label` 만 보여 준다 (서버가 값을 추가해도 `PROTOCOL_VERSION` 은 오르지 않는다).

use living_world_domain::ids::LocationId;
use living_world_domain::map::Bearing;
use living_world_domain::roamer::{Attitude, RoamerSize, Tier, Trend};
use living_world_domain::time::GameTime;
use serde::{Deserialize, Serialize};

/// 규모·표시 단계의 선로 이름 (정의는 `domain::roamer`, 서버가 쓰는 같은 타입이다).
pub type NearbySize = RoamerSize;
pub type NearbyTier = Tier;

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

impl NearbyKind {
    /// 직렬화 이름 (장면 표의 `kind` 조건과 같다).
    pub fn as_str(self) -> &'static str {
        match self {
            NearbyKind::MonsterGroup => "monster_group",
            NearbyKind::Traveller => "traveller",
            NearbyKind::Caravan => "caravan",
            NearbyKind::Patrol => "patrol",
            NearbyKind::Landmark => "landmark",
            NearbyKind::Sign => "sign",
        }
    }
}

/// 주변 목록의 항목 하나.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NearbyEntry {
    pub id: NearbyId,
    pub kind: NearbyKind,
    pub tier: Tier,
    /// 표시 이름. 먼 곳·흔적은 분류 이름("무리", "발자국")이다.
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<RoamerSize>,
    pub attitude: Attitude,
    pub bearing: Bearing,
    /// 가까움은 0.5 km 단위, 그 밖은 1 km 단위로 반올림한 거리.
    pub distance_km: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trend: Option<Trend>,
    /// `landmark` 만: 해당 장소 ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location_id: Option<LocationId>,
    /// 가까움 단계 몬스터 무리에 특이 이상 개체가 있다는 힌트 (D-045, V3-A). 등급·칭호·특성·편차는 접촉 전에 알 수 없다. 없으면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notable: Option<bool>,
    /// 적대·가시 몬스터가 전투를 시작할 수 있을 만큼 가깝다 (0.5 km 이하, `approach_nearby` 접촉 확정 거리와 같음, design/29 5.3).
    /// 없으면 `false`. 클라이언트는 거리 상수로 판정하지 않는다.
    #[serde(default, skip_serializing_if = "is_false")]
    pub engageable: bool,
    /// 다른 플레이어의 전투가 이 개체를 잠갔다 = "조우 중" (D-190). 접근·전투 요청은 `ENCOUNTER_LOCKED` 로 거절된다. 없으면 `false`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub engaged: bool,
    /// 이 항목의 그림 자산 이름 (design/30 1절). 없으면 클라이언트가 `kind` 로 고른다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<String>,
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

fn is_false(value: &bool) -> bool {
    !value
}
