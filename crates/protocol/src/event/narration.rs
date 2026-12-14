//! 이동 서술 `narration` (D-013): 상태 변경이 아니라 서술이라 `state_version` 은 오르지 않는다.

use living_world_domain::ids::LocationId;
use living_world_domain::map::Terrain;
use serde::{Deserialize, Serialize};

/// 서술 계기. 클라이언트가 모르는 값은 `text` 만 보여 준다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NarrationTrigger {
    TerrainChange,
    TimeOfDay,
    LandmarkPassed,
    SignAhead,
    TravellerSeen,
    Progress,
}

/// 조우가 열린 경위.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncounterSource {
    /// 개체와 무관한 기습.
    Ambush,
    /// 적대 개체가 먼저 발견했다.
    Noticed,
    /// 플레이어가 `approach_nearby` 로 접근했다.
    Approach,
    /// 던전 전투 방에서 열렸다 (`dungeon_room` 이 함께 온다).
    Dungeon,
}

/// `narration` 페이로드: 계기, 계기에 따른 값, 서버 템플릿 문장.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Narration {
    pub trigger: NarrationTrigger,
    /// `terrain_change`: 새 지형.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<Terrain>,
    /// `landmark_passed`: 지나친 장소.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location_id: Option<LocationId>,
    /// `progress`: 남은 거리.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remaining_km: Option<f64>,
    /// 문장 변형 (예: `traveller_seen` 의 `meeting`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    pub text: String,
}
