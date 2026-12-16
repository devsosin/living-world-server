//! 계층별 요청 만들기(입력 요약 + 출력 JSON 스키마)와 응답 파싱.

use living_world_protocol::{AiLayer, ProposalBody, RejectReason};
use llmapi::{JsonSchema, LlmRequest, Thinking};
use serde::Serialize;
use serde_json::{Value, json};

use crate::llm::tier_of;

/// Chief 프롬프트 버전 (녹화 키의 일부이므로 프롬프트가 바뀌면 올린다).
pub const PROMPT_CHIEF: &str = "chief-v1";

/// World 프롬프트 버전.
pub const PROMPT_WORLD: &str = "world-v1";

/// 출력 토큰 상한 (제안은 짧다).
const MAX_OUTPUT_TOKENS: u32 = 400;

/// 세력 요약: AI 가 알 수 있는 공개 정보만.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FactionBrief {
    pub id: String,
    pub food: u32,
    pub troops: u32,
}

/// Chief 에게 주는 입력 요약.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChiefBrief {
    pub proposer: String,
    pub factions: Vec<FactionBrief>,
    /// 이 세력 영토 주변 위험도 (0~100).
    pub risk: u8,
    pub trade_blocked: bool,
}

/// World 에게 주는 입력 요약.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorldBrief {
    /// 시작할 수 있는 사건 템플릿 ID (서버가 정한 허용 목록).
    pub templates: Vec<String>,
    pub regions: Vec<String>,
    pub factions: Vec<String>,
    /// 최근 사건 템플릿 ID (재발 억제 참고).
    pub recent_events: Vec<String>,
}

/// Chief 요청 (등급 Chief).
pub fn chief_request(brief: &ChiefBrief) -> LlmRequest {
    request(
        AiLayer::Chief,
        "너는 한 세력의 족장·지휘관이다. 서버가 허용한 행동 하나만 제안한다. 서버가 검증하며, 어긴 제안은 버려진다.",
        PROMPT_CHIEF,
        chief_schema(),
        &brief,
    )
}

/// World 요청 (등급 World).
pub fn world_request(brief: &WorldBrief) -> LlmRequest {
    request(
        AiLayer::World,
        "너는 세계의 흐름을 정하는 서술자다. 허용된 사건 템플릿 중 하나를 골라 지역과 세력을 정한다. 새 사건 유형은 만들지 않는다.",
        PROMPT_WORLD,
        world_schema(),
        &brief,
    )
}

/// 응답 본문을 제안으로 파싱한다. 형식 오류·모르는 필드·계층과 맞지 않는 종류는 거부한다.
///
/// # Errors
/// `SchemaInvalid`, `LayerMismatch`.
pub fn parse_body(layer: AiLayer, text: &str) -> Result<ProposalBody, RejectReason> {
    let body: ProposalBody = serde_json::from_str(text).map_err(|_| RejectReason::SchemaInvalid)?;
    match (layer, &body) {
        (AiLayer::Chief, ProposalBody::Chief { .. })
        | (AiLayer::World, ProposalBody::World { .. }) => Ok(body),
        _ => Err(RejectReason::LayerMismatch),
    }
}

fn request(
    layer: AiLayer,
    system: &str,
    version: &str,
    schema: Value,
    brief: &impl Serialize,
) -> LlmRequest {
    LlmRequest::new(tier_of(layer))
        .system(system)
        .user(serde_json::to_string(brief).unwrap_or_default())
        .json_schema(JsonSchema::new(version, schema))
        .max_output_tokens(MAX_OUTPUT_TOKENS)
        .thinking(Thinking::Low)
        .prompt_version(version)
}

fn chief_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "type": { "const": "chief" },
            "action": {
                "type": "object",
                "properties": {
                    "action": { "enum": ["scout", "attack", "supply", "negotiate", "wait"] },
                    "target": { "type": "string" },
                    "kind": { "enum": ["food", "troops"] }
                },
                "required": ["action"]
            }
        },
        "required": ["type", "action"],
        "additionalProperties": false
    })
}

fn world_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "type": { "const": "world" },
            "template_id": { "type": "string" },
            "region_id": { "type": "string" },
            "factions": { "type": "array", "items": { "type": "string" } }
        },
        "required": ["type", "template_id", "region_id"],
        "additionalProperties": false
    })
}
