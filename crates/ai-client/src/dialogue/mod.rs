//! NPC 대사 (SRV-70, design/07·08, D-106 D): 서버가 고른 템플릿 대사(= 사실)를 NPC 의 성격·기억에 맞춰 다시 말하게 한다.
//! 선택지·행동·수치는 AI 입력도 출력도 아니다: AI 는 한두 문장의 대사만 돌려주고, 새 숫자가 있으면 검증에서 버려져
//! 템플릿 대사가 그대로 남는다. 소형(NPC 등급) 모델을 쓴다.

mod check;
mod request;

pub(crate) use request::persona_prompt;
pub use request::{
    DialogueBrief, MAX_DIALOGUE_LINES, MAX_MEMORY_CHARS, PROMPT_DIALOGUE, dialogue_request,
    parse_dialogue_lines, trim_memory,
};

#[cfg(test)]
mod tests;
