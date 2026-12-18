//! 계층별 요청 만들기(입력 요약 + 출력 JSON 스키마)와 응답 파싱.

use living_world_domain::event::{SPAWNABLE_TEMPLATES, template};
use living_world_domain::faction::{Diplomacy, Faction};
use living_world_protocol::{AiLayer, ProposalBody, RejectReason};
use living_world_rules::chief::temperament_of;
use living_world_rules::events::{SpawnContext, can_start};
use llmapi::{JsonSchema, LlmRequest, Thinking};
use serde::Serialize;
use serde_json::{Value, json};

use crate::llm::{THINKING_HEADROOM_TOKENS, tier_of};

/// Chief 프롬프트 버전 (녹화 키의 일부이므로 프롬프트가 바뀌면 올린다).
pub const PROMPT_CHIEF: &str = "chief-v2";

/// World 프롬프트 버전.
pub const PROMPT_WORLD: &str = "world-v2";

/// 출력 토큰 상한 (제안은 짧다).
const MAX_OUTPUT_TOKENS: u32 = 400;

/// 병력이 이 비율(%) 이하면 `weaker`, 이상이면 `stronger` (내 병력 대비).
const WEAKER_PERCENT: u64 = 67;
const STRONGER_PERCENT: u64 = 150;

/// 최근 사건으로 보여 주는 개수.
const RECENT_EVENTS: usize = 5;

/// 자기 세력 요약: Chief 는 자기 자원·기질은 안다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OwnBrief {
    pub id: String,
    /// 세력 기질 (`raider`·`defender`·`trader`).
    pub temperament: String,
    pub food: u32,
    pub troops: u32,
    pub troops_cap: u32,
}

/// 다른 세력 요약: **공개 정보만**. 식량·병력 수치·자원은 주지 않고, 외교 상태와 대략의 병력 비교만 준다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NeighborBrief {
    pub id: String,
    /// 내 세력에서 본 외교 상태 (`peace`·`tension`·`war`).
    pub diplomacy: String,
    /// 내 병력 대비 대략의 규모 (`weaker`·`even`·`stronger`).
    pub strength: String,
}

/// Chief 에게 주는 입력 요약.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChiefBrief {
    pub proposer: String,
    pub own: OwnBrief,
    /// 다른 세력들 (공개 정보만).
    pub factions: Vec<NeighborBrief>,
    /// 이 세력 영토 주변 위험도 (0~100).
    pub risk: u8,
    pub trade_blocked: bool,
}

/// 지금 시작할 수 있는 사건 하나: 템플릿과 그 템플릿이 시작할 수 있는 지역들 (서버가 규칙으로 미리 거른다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorldOption {
    pub template: String,
    pub regions: Vec<String>,
}

/// World 에게 주는 입력 요약.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorldBrief {
    /// 지금 시작할 수 있는 (템플릿, 지역들). 이 안에서만 고를 수 있고 새 유형은 없다 (D-107).
    pub options: Vec<WorldOption>,
    pub factions: Vec<String>,
    /// 최근 사건 템플릿 ID (재발 억제 참고).
    pub recent_events: Vec<String>,
}

/// 세력의 지금 상태에서 Chief 입력 요약을 만든다. 다른 세력의 비공개 정보(자원)는 담지 않는다.
pub fn chief_brief(own: &Faction, all: &[Faction], risk: u8, trade_blocked: bool) -> ChiefBrief {
    let mine = u64::from(own.resources.troops.max(1));
    let factions = all
        .iter()
        .filter(|other| other.id != own.id)
        .map(|other| {
            let theirs = u64::from(other.resources.troops);
            let strength = if theirs * 100 <= mine * WEAKER_PERCENT {
                "weaker"
            } else if theirs * 100 >= mine * STRONGER_PERCENT {
                "stronger"
            } else {
                "even"
            };
            let diplomacy = match own.diplomacy_with(&other.id) {
                Some(Diplomacy::Peace) => "peace",
                Some(Diplomacy::War) => "war",
                Some(Diplomacy::Tension) | None => "tension",
            };
            NeighborBrief {
                id: other.id.0.clone(),
                diplomacy: diplomacy.to_owned(),
                strength: strength.to_owned(),
            }
        })
        .collect();
    ChiefBrief {
        proposer: own.id.0.clone(),
        own: OwnBrief {
            id: own.id.0.clone(),
            temperament: temperament_of(&own.id).as_str().to_owned(),
            food: own.resources.food,
            troops: own.resources.troops,
            troops_cap: own.troops_cap,
        },
        factions,
        risk,
        trade_blocked,
    }
}

/// 지금 월드에서 World 입력 요약을 만든다: `can_start` 를 통과하는 (템플릿, 지역)만 선택지로 준다 (밀도·점유·보호·쿨다운은
/// 서버가 미리 거른다). 고를 것이 없으면 `options` 가 비어 호출하지 않아도 된다.
pub fn world_brief(ctx: &SpawnContext<'_>) -> WorldBrief {
    let options = SPAWNABLE_TEMPLATES
        .iter()
        .filter_map(|id| {
            let template = template(id)?;
            let regions: Vec<String> = ctx
                .regions
                .iter()
                .filter(|region| can_start(ctx, &[], template, &region.id).is_ok())
                .map(|region| region.id.0.clone())
                .collect();
            (!regions.is_empty()).then(|| WorldOption {
                template: (*id).to_owned(),
                regions,
            })
        })
        .collect();
    WorldBrief {
        options,
        factions: ctx.factions.iter().map(|f| f.id.0.clone()).collect(),
        recent_events: ctx
            .events
            .iter()
            .rev()
            .take(RECENT_EVENTS)
            .map(|event| event.template.0.clone())
            .collect(),
    }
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
        .max_output_tokens(MAX_OUTPUT_TOKENS + THINKING_HEADROOM_TOKENS)
        .thinking(Thinking::Low)
        .prompt_version(version)
}

fn chief_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "type": { "enum": ["chief"] },
            "action": {
                "anyOf": [
                    {
                        "type": "object",
                        "properties": { "action": { "enum": ["wait"] } },
                        "required": ["action"],
                        "additionalProperties": false
                    },
                    {
                        "type": "object",
                        "properties": {
                            "action": { "enum": ["scout", "attack", "negotiate"] },
                            "target": { "type": "string" }
                        },
                        "required": ["action", "target"],
                        "additionalProperties": false
                    },
                    {
                        "type": "object",
                        "properties": {
                            "action": { "enum": ["supply"] },
                            "kind": { "enum": ["food", "troops"] }
                        },
                        "required": ["action", "kind"],
                        "additionalProperties": false
                    }
                ]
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
            "type": { "enum": ["world"] },
            "template_id": { "type": "string" },
            "region_id": { "type": "string" },
            "factions": { "type": "array", "items": { "type": "string" } }
        },
        "required": ["type", "template_id", "region_id", "factions"],
        "additionalProperties": false
    })
}
