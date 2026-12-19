//! 전투 시작 정보: `battle_started` 이벤트 본문이자 스냅샷의 정적 부분.

use living_world_domain::EntityId;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::map::BattleTerrain;
use living_world_domain::monster::Variant;
use living_world_rules::battle::constants::MELEE_RANGE;
use serde::{Deserialize, Serialize};

use super::id::{BattleId, BattleSide};
use crate::growth::CharacterJob;
use crate::item::WeaponType;
use crate::squad::UnitSkillState;

/// 전투 맵 크기 (단위, 좌표는 `0..=width`, `0..=height`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BattleMap {
    pub width: f64,
    pub height: f64,
}

/// 전투가 벌어진 곳 (`battle_started.place`·`battle_ended.place`, 선택): 월드 지도 좌표와 지역 이름.
/// 플레이 로그가 "어디서 싸웠나" 를 보이는 데 쓴다. 위치를 모르면 생략한다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattlePlace {
    pub x: f64,
    pub y: f64,
    /// 그 지점이 속한 지역 이름.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
}

/// 전투 배경 정보 (`battle_started.setting`, 선택). 클라이언트가 배경 그림을 고르는 데 쓴다.
/// 전투 규칙에는 영향이 없고 `PROTOCOL_VERSION` 은 그대로다 (SRV-131).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleSetting {
    pub terrain: BattleTerrain,
}

/// 참가 유닛의 외형 단서: 클라이언트가 스프라이트를 고르는 데 쓴다 (모두 선택, 모르는 값은 생략).
/// 전투 규칙에는 영향이 없고 `PROTOCOL_VERSION` 은 그대로다 (open-questions 126).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitAppearance {
    /// 몬스터(적·포획 개체)의 종 ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species: Option<MonsterSpeciesId>,
    /// 플레이어 캐릭터의 직업.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<CharacterJob>,
    /// 손에 든 무기의 계열.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_type: Option<WeaponType>,
    /// 부대의 용병이면 `true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mercenary: Option<bool>,
}

/// 참가 유닛의 변하지 않는 정보.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleUnitInfo {
    pub id: EntityId,
    pub side: BattleSide,
    /// 플레이어 캐릭터면 `true` (직접 입력 대상).
    pub is_player: bool,
    /// 이 유닛을 거느린 플레이어 캐릭터 (공동 전투의 아군만, D-188). 플레이어가 하나인 전투와 적은 생략한다 — 생략하면 모두 내 것이다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<EntityId>,
    pub max_hp: u32,
    pub max_mp: u32,
    /// 일반 공격 사거리 (전투 맵 단위, 규칙 24 부터 유닛마다 다르다). 옛 저장본은 근접 사거리(1.5)다.
    #[serde(default = "melee_range")]
    pub attack_range: f64,
    /// 외형 단서. 모르면 생략한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<UnitAppearance>,
    /// 포획 몬스터(아군)의 레벨. 아니면 생략한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    /// 해금한 고유 스킬. 전투 시작 때 쿨다운은 모두 0 이라 `cooldown` 은 생략한다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<UnitSkillState>,
    /// 개체 변이 (D-045). 적 몬스터도 싣는다. 일반 개체(옛 저장본)는 생략하고 프레임에는 없다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<Variant>,
}

/// `battle_started` 본문. 월드 이벤트라 `state_version` 이 오른다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleStartInfo {
    pub battle_id: BattleId,
    pub map: BattleMap,
    /// 틱 간격(ms). 클라이언트가 프레임 사이를 보간한다.
    pub tick_ms: u32,
    /// 틱 상한. 도달하면 전투가 끝난다.
    pub max_ticks: u32,
    pub units: Vec<BattleUnitInfo>,
    /// 전투 배경 정보. 위치를 모르거나 옛 저장본이면 생략한다 (클라이언트는 단색 필드로 폴백).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<BattleSetting>,
    /// 전투가 벌어진 월드 좌표·지역. 월드 엔진이 이벤트를 확정할 때 채운다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<BattlePlace>,
}

/// 옛 저장본(`attack_range` 없음)의 일반 공격 사거리.
fn melee_range() -> f64 {
    MELEE_RANGE
}
