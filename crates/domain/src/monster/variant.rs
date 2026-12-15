//! 개체 변이 칭호·특성 정의의 표 모양 (D-045, design/26·27). **모양과 핸들러 자리만** 있고 게임플레이는 없다:
//! 특성 효과 유형(`TraitEffect`)은 SRV-113~117(server#188~#192)이 유형 하나씩 채운다.
//! 지금은 유형이 없어 시드 행이 하나도 있을 수 없다 (`[]`). 유형을 더하면 `rules` 의 효과 `match` 가 컴파일 오류로 알려 준다.

use serde::{Deserialize, Serialize};

/// 특성 효과 유형. 유형마다 `rules` 에 핸들러 하나를 둔다 (아직 유형 없음).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum TraitEffect {}

/// 개체 특성 하나 (`catalog.variant_traits`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VariantTraitDef {
    pub id: String,
    pub name: String,
    pub description: String,
    /// 효과들. 각각 `type` 을 가진다.
    pub effects: Vec<TraitEffect>,
}

/// 개체 변이 칭호 (`catalog.variant_titles`): 서버가 만든 한국어 칭호의 재료.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VariantTitleDef {
    pub id: String,
    pub name: String,
}
