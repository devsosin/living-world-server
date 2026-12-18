//! 의뢰 제안 요청 만들기와 응답 검증.

use living_world_domain::npc::NpcPersona;
use living_world_protocol::{AiLayer, RejectReason};
use living_world_rules::quest::{offer_text_ok, template};
use llmapi::{JsonSchema, LlmRequest, Thinking};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::dialogue::persona_prompt;
use crate::llm::{THINKING_HEADROOM_TOKENS, tier_of};

/// 의뢰 프롬프트 버전 (녹화 키의 일부이므로 프롬프트가 바뀌면 올린다).
pub const PROMPT_QUEST: &str = "npc-quest-v2";

/// 의뢰 제안 프롬프트의 머리말. 뒤에 대사와 같은 공통 규칙과 NPC 별 지침이 붙는다.
const QUEST_INTRO: &str = "너는 주어진 성격의 NPC 다. 후보 의뢰 중 지금 플레이어에게 어울리는 하나를 골라 template_id 로 답하고, 그 의뢰를 성격에 맞는 말투로 제안한다. 후보의 문구(offer)에 있는 사실(숫자·장소)만 쓴다.";

/// 출력 토큰 상한.
const MAX_OUTPUT_TOKENS: u32 = 260;

/// 고를 수 있는 템플릿 하나: 이름과 서버 문구뿐이다 (수치 필드 없음).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QuestOptionBrief {
    pub template_id: String,
    pub title: String,
    /// 서버 템플릿 제안 문구. 이 안의 사실(숫자)만 쓸 수 있다.
    pub offer: String,
}

/// 의뢰 제안에 주는 입력: NPC 가 아는 것(이름·역할·성격·플레이어와의 기억)과 허용 후보.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QuestBrief {
    pub speaker: String,
    pub role: String,
    pub traits: Vec<String>,
    /// 성격 데이터 (SRV-492). 프롬프트의 NPC 별 지침을 만드는 재료이고 입력 JSON 에는 따로 싣지 않는다.
    #[serde(skip)]
    pub persona: Option<NpcPersona>,
    pub memory: Vec<String>,
    pub options: Vec<QuestOptionBrief>,
}

/// 검증을 통과한 선택: 후보 안의 템플릿 ID 와 사실을 바꾸지 않은 문구.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestPick {
    pub template_id: String,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QuestBody {
    template_id: String,
    text: String,
}

/// 의뢰 요청 (개별 등급: 짧은 지연·작은 모델, 계층 `Individual` 의 예산을 쓴다).
pub fn quest_request(brief: &QuestBrief) -> LlmRequest {
    LlmRequest::new(tier_of(AiLayer::Individual))
        .system(persona_prompt(
            QUEST_INTRO,
            "의뢰 문구",
            brief.persona.as_ref(),
        ))
        .user(serde_json::to_string(brief).unwrap_or_default())
        .json_schema(JsonSchema::new(PROMPT_QUEST, schema(brief)))
        .max_output_tokens(MAX_OUTPUT_TOKENS + THINKING_HEADROOM_TOKENS)
        .thinking(Thinking::Low)
        .prompt_version(PROMPT_QUEST)
}

/// 응답을 읽고 검증한다: 스키마, 후보 안의 템플릿, 문구의 길이와 숫자.
///
/// # Errors
/// 스키마가 맞지 않으면 `SchemaInvalid`, 후보에 없는 템플릿이면 `UnknownTemplate`.
pub fn parse_quest(allowed: &[String], raw: &str) -> Result<QuestPick, RejectReason> {
    let body: QuestBody = serde_json::from_str(raw).map_err(|_| RejectReason::SchemaInvalid)?;
    if !allowed.contains(&body.template_id) {
        return Err(RejectReason::UnknownTemplate);
    }
    let template = template(&body.template_id).ok_or(RejectReason::UnknownTemplate)?;
    if !offer_text_ok(template, &body.text) {
        return Err(RejectReason::SchemaInvalid);
    }
    Ok(QuestPick {
        template_id: body.template_id,
        text: body.text.trim().to_owned(),
    })
}

fn schema(brief: &QuestBrief) -> Value {
    let ids: Vec<&str> = brief
        .options
        .iter()
        .map(|option| option.template_id.as_str())
        .collect();
    json!({
        "type": "object",
        "properties": {
            "template_id": { "type": "string", "enum": ids },
            "text": { "type": "string" }
        },
        "required": ["template_id", "text"],
        "additionalProperties": false
    })
}
