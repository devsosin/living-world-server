//! 주요 NPC 정의 (design/08·21·27): 장소·세력·역할과 규칙 기반 템플릿 대화 트리. 템플릿 대사는 AI 없이도 완결이고, AI 대사(SRV-70)는 그 위에 얹는다.
//! 대화 트리는 서버 데이터이고 선택의 상태 변경은 `ChoiceAction` 이 가리키는 평소 행동으로만 일어난다.

mod affinity;
mod def;
mod memory;
mod persona;
mod validate;

pub use affinity::{AFFINITY_MAX, AffinityBand, BAND_STARTS, BondGreeting, NpcAffinity};
pub use def::{ChoiceAction, DialogueChoice, DialogueNode, NpcDef, NpcRole, START_NODE};
pub use memory::{MAX_NOTE_CHARS, MAX_NOTES, NpcMemory};
pub use persona::{
    MAX_PERSONA_FACTS, MAX_PERSONA_OPENINGS, MIN_PERSONA_OPENINGS, NpcPersona, Opening, Pick,
    SpeechTone, Talkativeness, Topic,
};

#[cfg(test)]
mod tests;
