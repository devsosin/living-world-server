//! 수련 창 계약 (design/35, D-153~D-155): 단계 한정 수련의 창이 지금 열려 있는지와 거친 진행 단계. 숨은 점수·호감도 값은 싣지 않는다.

use serde::{Deserialize, Serialize};

/// 레벨 구간 (양끝 포함).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelRange {
    pub min: u32,
    pub max: u32,
}

/// 스냅샷 `character.training_window`: 보여 줄 수련 창 하나 (단계가 없으면 빠진다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrainingWindowView {
    pub stage_id: String,
    /// 지금 열려 있는가: 단계 장소에 있고 레벨이 구간 안이다. 닫혀도 이미 얻은 숨은 점수는 남는다.
    pub open: bool,
    pub level_range: LevelRange,
    /// 숨은 단련의 거친 5단계 (0~4). 점수 자체는 서버만 안다.
    pub hidden_tier: u8,
    /// 그 단계의 거친 문구 (서버가 정한 문장, 수련 화면에 그대로 보인다).
    pub hidden_phrase: String,
}

/// 수련 창이 닫힌 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrainingWindowCloseReason {
    /// 레벨이 구간을 넘었다 (D-153 A 의 유일한 이유).
    Level,
}
