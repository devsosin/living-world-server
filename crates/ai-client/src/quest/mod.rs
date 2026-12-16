//! NPC 의뢰 제안 (SRV-178, design/08, D-106 D): 서버가 조건을 통과한 의뢰 템플릿 후보를 주면, NPC 의 AI 는 그중 하나를 고르고
//! 제안 문구만 쓴다. 목표·보상·장소 같은 수치는 입력에도 출력에도 없다 (서버 표만 쓴다). 후보에 없는 템플릿이나 템플릿 문구에
//! 없는 숫자는 검증에서 버려지고, 그러면 서버가 표의 첫 후보와 템플릿 문구로 제안한다.

mod request;

pub use request::{
    PROMPT_QUEST, QuestBrief, QuestOptionBrief, QuestPick, parse_quest, quest_request,
};

#[cfg(test)]
mod tests;
