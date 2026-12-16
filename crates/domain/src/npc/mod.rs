//! 주요 NPC 정의 (design/08·21·27): 장소·세력·역할과 규칙 기반 템플릿 대화 트리. AI 는 쓰지 않는다.
//! 대화 트리는 서버 데이터이고 선택의 상태 변경은 `ChoiceAction` 이 가리키는 평소 행동으로만 일어난다.

mod def;
mod validate;

pub use def::{ChoiceAction, DialogueChoice, DialogueNode, NpcDef, NpcRole, START_NODE};

#[cfg(test)]
mod tests;
