//! 연출 서술 요청 만들기와 응답 검증.

use std::mem::take;

use living_world_protocol::AiLayer;
use living_world_protocol::RejectReason;
use llmapi::{JsonSchema, LlmRequest, Thinking};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::llm::{THINKING_HEADROOM_TOKENS, tier_of};

/// 연출 프롬프트 버전 (녹화 키의 일부이므로 프롬프트가 바뀌면 올린다).
pub const PROMPT_STAGING: &str = "staging-v1";

/// 연출 서술 길이 상한 (글자 수). 한두 문장이다.
pub const MAX_STAGING_CHARS: usize = 240;

/// 출력 토큰 상한.
const MAX_OUTPUT_TOKENS: u32 = 200;

/// 연출에 주는 입력: 사건 종류와 서버 템플릿 문장(= 사실).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StagingBrief {
    /// 이벤트 종류 코드 (`world_event_started` 등).
    pub kind: String,
    /// 서버 템플릿 문장. 이 안의 사실(이름·수치)만 쓸 수 있다.
    pub text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StagingBody {
    text: String,
}

/// 연출 요청 (개별 서술 등급: 짧은 지연·작은 모델, 계층 `Individual` 의 예산을 쓴다).
pub fn staging_request(brief: &StagingBrief) -> LlmRequest {
    LlmRequest::new(tier_of(AiLayer::Individual))
        .system("너는 사건을 한두 문장으로 풀어 쓰는 서술자다. 주어진 문장의 사실(이름·수치)만 쓰고 새 사실·새 수치를 만들지 않는다.")
        .user(serde_json::to_string(brief).unwrap_or_default())
        .json_schema(JsonSchema::new(PROMPT_STAGING, schema()))
        .max_output_tokens(MAX_OUTPUT_TOKENS + THINKING_HEADROOM_TOKENS)
        .thinking(Thinking::Low)
        .prompt_version(PROMPT_STAGING)
}

/// 응답을 서술 문장으로 읽고 검증한다: 스키마, 비어 있지 않음, 길이 상한, **템플릿에 없는 숫자 금지**.
///
/// # Errors
/// 쓸 수 없는 응답이면 `SchemaInvalid`.
pub fn parse_staging(template: &str, raw: &str) -> Result<String, RejectReason> {
    let body: StagingBody = serde_json::from_str(raw).map_err(|_| RejectReason::SchemaInvalid)?;
    check_staging(template, &body.text)?;
    Ok(body.text.trim().to_owned())
}

/// 서술 문장 하나를 사실(템플릿)과 맞춰 본다. 엔진이 받을 때도 같은 검사를 한다.
///
/// # Errors
/// 비었거나 너무 길거나 템플릿에 없는 숫자가 있으면 `SchemaInvalid`.
pub fn check_staging(template: &str, text: &str) -> Result<(), RejectReason> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MAX_STAGING_CHARS {
        return Err(RejectReason::SchemaInvalid);
    }
    let known = numbers(template);
    if numbers(text).iter().any(|number| !known.contains(number)) {
        return Err(RejectReason::SchemaInvalid);
    }
    Ok(())
}

/// 글 속 숫자 덩어리들.
fn numbers(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            current.push(ch);
        } else if !current.is_empty() {
            found.push(take(&mut current));
        }
    }
    if !current.is_empty() {
        found.push(current);
    }
    found
}

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": { "text": { "type": "string" } },
        "required": ["text"],
        "additionalProperties": false
    })
}
