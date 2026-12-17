//! 특수 행동과 자동 발견 계약 (design/29 3.1·6.8, D-073·D-098·D-099).
//!
//! "주변 살피기" 행동은 없다: `look_around`·`looked_around`·`via_look` 은 계약에 없고, 게이지 값·단계 숫자는
//! 플레이어에게 내리지 않는다(결과인 힌트·흔적만 보인다). 오류 코드도 새로 만들지 않는다.

use living_world_domain::map::Bearing;
use living_world_domain::time::GameTime;
use serde::{Deserialize, Serialize};

use crate::action::ActionId;

/// 특수 행동의 종류. 알 수 없는 값은 `Unknown` 으로 읽고(거부하지 않는다) 클라이언트는 `discovery` 처럼 그린다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpecialActionKind {
    /// 새 발견 (흔적에 닿음, 던전 입구 도착).
    Discovery,
    /// 자동 발견으로 드러난 숨은 요소.
    Hidden,
    /// NPC 대화 (`talk_npc`, PHASE 2).
    Npc,
    /// 사건이 연 선택.
    Event,
    /// 훈련장 지점에 묶인 상시 행동 (허수아비 공격·자동 수련, D-160). 새 행동 ID 없이 기존 행동에 붙는 표지다.
    Training,
    #[serde(other)]
    Unknown,
}

/// 스냅샷 `special_actions[]` 항목이자 `special_action_offered` 의 본문.
/// 기존 행동에 붙는 상황 표지다: 제출은 `POST /actions` 에 `action_id`·`target_id` 를 그대로 보낸다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpecialAction {
    /// 결정적 ID (`sa_<action_id>_<target_id>`, D-099).
    pub id: String,
    pub kind: SpecialActionKind,
    pub label: String,
    /// 짧은 안내 ("게임 20분").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// 항상 `available_actions` 에도 있는 행동 ID.
    pub action_id: ActionId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<String>,
    /// 이 시각(게임 초) 뒤에는 사라진다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_seconds: Option<GameTime>,
}

/// 스냅샷 `exploration`: 현재 구역에서 지금 유효한 자동 발견 힌트. 게이지 값은 내리지 않는다.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ExplorationView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<ExplorationHint>,
}

/// 힌트 한 건: `step` 1 = 막연한 느낌(방위 없음), 2 = 방위. 내부 게이지 단계(2·4·6)가 아니다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExplorationHint {
    pub step: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bearing: Option<Bearing>,
}

#[cfg(test)]
mod tests;
