//! 장면 표 (design/30 1절, 시드 `catalog/seed/scenes.json`): 상황 키에서 후보 자산 이름 목록으로.
//!
//! 서버는 상황에 맞는 그림을 **이름 하나**로만 보낸다. 이 모듈은 표의 모양만 정의하고, 고르는 규칙은
//! `rules::scene` 이 가진다. 규칙을 바꾸려면 시드만 고친다.

use serde::{Deserialize, Serialize};

use crate::map::Terrain;
use crate::time::DayPhase;

/// 표 행이 쓰이는 곳(용도). 같은 상황 키라도 용도마다 그림이 다르다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SceneUse {
    /// 캐릭터가 선 곳의 장면 배경 (스냅샷 `scene.art`).
    Scene,
    /// 주변 항목의 그림 (`nearby.entries[].art`).
    Nearby,
}

impl SceneUse {
    /// 해시 입력과 로그에 쓰는 이름.
    pub fn as_str(self) -> &'static str {
        match self {
            SceneUse::Scene => "scene",
            SceneUse::Nearby => "nearby",
        }
    }
}

/// 던전 안 깊이 단계.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SceneDepth {
    /// 입구 방.
    Entrance,
    /// 입구와 보스 방 사이.
    Inner,
    /// 보스 방.
    Boss,
}

/// 장면 표의 행 하나. 값이 있는 조건은 모두 맞아야 하고, 없는 조건은 상관없다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneRule {
    pub id: String,
    #[serde(rename = "use")]
    pub usage: SceneUse,
    /// 장소 종류(`settlement`·`trade_road`·`dungeon` …) 또는 주변 항목 종류(`monster_group` …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<Terrain>,
    /// 지역 ID (예: 왕국 주변).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<DayPhase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<SceneDepth>,
    /// 값이 클수록 먼저 쓴다. 같으면 조건이 많은 행, 그래도 같으면 ID 순.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub priority: u32,
    /// 후보 자산 이름 (`design/prompts/assets.json` 의 `id`).
    pub art: Vec<String>,
}

impl SceneRule {
    /// 값이 있는 조건의 수 (같은 우선순위에서 더 구체적인 행을 고르는 기준).
    pub fn specificity(&self) -> usize {
        [
            self.kind.is_some(),
            self.terrain.is_some(),
            self.region.is_some(),
            self.period.is_some(),
            self.depth.is_some(),
        ]
        .into_iter()
        .filter(|set| *set)
        .count()
    }
}

/// 자산 이름 규칙: 소문자·숫자·밑줄만, 비어 있지 않다 (`assets.json` 의 id 규칙).
pub fn is_asset_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}
