//! NPC 대사 요청 만들기. 응답 검증은 연출 서술과 같다 (`parse_staging`: 길이 상한, 템플릿에 없는 숫자 금지).

use living_world_protocol::AiLayer;
use llmapi::{JsonSchema, LlmRequest, Thinking};
use serde::Serialize;
use serde_json::{Value, json};

use crate::llm::tier_of;

/// 대사 프롬프트 버전 (녹화 키의 일부이므로 프롬프트가 바뀌면 올린다).
pub const PROMPT_DIALOGUE: &str = "npc-dialogue-v1";

/// 기억 요약 전체의 글자 수 상한 (컨텍스트 길이 상한, design/08).
pub const MAX_MEMORY_CHARS: usize = 240;

/// 출력 토큰 상한.
const MAX_OUTPUT_TOKENS: u32 = 200;

/// 대사에 주는 입력. NPC 가 알 수 있는 것(이름·역할·성격·플레이어와의 기억)과 서버 템플릿 대사뿐이다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DialogueBrief {
    pub speaker: String,
    /// 역할 코드 (`class_instructor` 등).
    pub role: String,
    pub traits: Vec<String>,
    /// 관계·사건 요약 (`trim_memory` 로 상한을 지킨다).
    pub memory: Vec<String>,
    /// 서버 템플릿 대사. 이 안의 사실(이름·수치)만 쓸 수 있다. (연출 서술 입력과 같은 필드명이다.)
    pub text: String,
}

/// 기억 요약을 글자 수 상한 안으로 줄인다: 앞(관계 한 줄)부터 채우고, 넘는 메모는 버린다.
pub fn trim_memory(lines: Vec<String>) -> Vec<String> {
    let mut used = 0;
    let mut kept = Vec::new();
    for line in lines {
        used += line.chars().count();
        if used > MAX_MEMORY_CHARS {
            break;
        }
        kept.push(line);
    }
    kept
}

/// 대사 요청 (개별 등급: 짧은 지연·작은 모델, 계층 `Individual` 의 예산을 쓴다).
pub fn dialogue_request(brief: &DialogueBrief) -> LlmRequest {
    LlmRequest::new(tier_of(AiLayer::Individual))
        .system("너는 주어진 성격의 NPC 다. 서버가 준 대사의 뜻(이름·수치·약속)은 그대로 두고, 성격과 기억에 맞는 말투로 한두 문장으로 다시 말한다. 새 사실·새 수치·새 보상을 만들지 않는다.")
        .user(serde_json::to_string(brief).unwrap_or_default())
        .json_schema(JsonSchema::new(PROMPT_DIALOGUE, schema()))
        .max_output_tokens(MAX_OUTPUT_TOKENS)
        .thinking(Thinking::Low)
        .prompt_version(PROMPT_DIALOGUE)
}

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": { "text": { "type": "string" } },
        "required": ["text"],
        "additionalProperties": false
    })
}
