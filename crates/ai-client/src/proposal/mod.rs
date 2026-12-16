//! AI 제안 파이프라인 (design/07): 입력 요약·스키마 만들기 → 응답 파싱(스키마) → 규칙 검증 → 버전·중복 검사.
//! AI 출력은 여기서 타입으로 파싱·검증되기 전에는 아무것도 바꾸지 못한다. 확정(원자적 반영)은 world-engine 의 몫이다.

mod flags;
mod request;
mod seen;
mod validate;

pub use flags::{AI_CHIEF_FACTIONS_KEY, ai_chief_factions};
pub use request::{
    ChiefBrief, NeighborBrief, OwnBrief, PROMPT_CHIEF, PROMPT_WORLD, WorldBrief, WorldOption,
    chief_brief, chief_request, parse_body, world_brief, world_request,
};
pub use seen::SeenProposals;
pub use validate::{Accepted, ValidationContext, decided, validate};

#[cfg(test)]
mod tests;
