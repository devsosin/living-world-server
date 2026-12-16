//! 결정적 모의 LLM (`AI_MODE=mock`, D-102): 같은 요청이면 같은 응답을 주고, 오류·지연·형식 오류·규칙 위반을 주입할 수 있다.
//! 응답은 제안 스키마에 맞는 JSON 이다 (입력 요약 JSON 에서 세력·지역·템플릿 ID 를 읽어 고른다).

use std::time::Duration;

use llmapi::{
    FinishReason, LlmClient, LlmError, LlmRequest, LlmResponse, ModelId, Provider, Tier, Usage,
    request_key,
};
use serde_json::{Value, json};
use tokio::time::sleep;

/// 모의 LLM 이 하는 일.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MockBehavior {
    /// 스키마에 맞는 제안 (입력에서 파생, 결정적).
    Valid,
    /// 스키마에 맞지만 규칙을 어기는 제안 (모르는 세력·템플릿).
    Violating,
    /// 깨진 JSON.
    Malformed,
    /// 이 오류로 실패.
    Fail(LlmError),
    /// 이만큼 기다린 뒤 `Valid` (타임아웃 시험).
    Slow(Duration),
}

/// 결정적 모의 LLM.
#[derive(Debug, Clone)]
pub struct MockLlm {
    behavior: MockBehavior,
}

impl MockLlm {
    pub fn new(behavior: MockBehavior) -> MockLlm {
        MockLlm { behavior }
    }
}

#[async_trait::async_trait]
impl LlmClient for MockLlm {
    async fn complete(&self, req: LlmRequest) -> Result<LlmResponse, LlmError> {
        let text = match &self.behavior {
            MockBehavior::Fail(error) => return Err(error.clone()),
            MockBehavior::Malformed => "{ 이건 JSON 이 아니다".to_owned(),
            MockBehavior::Violating => violating(&req).to_string(),
            MockBehavior::Valid => valid(&req).to_string(),
            MockBehavior::Slow(delay) => {
                sleep(*delay).await;
                valid(&req).to_string()
            }
        };
        Ok(response(&req, text))
    }
}

fn response(req: &LlmRequest, text: String) -> LlmResponse {
    let prompt_chars = req.system.as_deref().map_or(0, str::len)
        + req.messages.iter().map(|m| m.content.len()).sum::<usize>();
    LlmResponse {
        usage: Usage {
            input_tokens: tokens(prompt_chars),
            output_tokens: tokens(text.len()),
            cached_input_tokens: 0,
            reasoning_tokens: 0,
        },
        text,
        latency: Duration::ZERO,
        tier: req.tier,
        provider: Provider::OpenAi,
        model: ModelId::new("mock"),
        response_id: None,
        finish_reason: FinishReason::Stop,
        prompt_version: req.prompt_version.clone(),
    }
}

/// 글자 4개 = 토큰 1개로 어림한 결정적 값.
fn tokens(chars: usize) -> u32 {
    u32::try_from(chars.div_ceil(4).max(1)).unwrap_or(u32::MAX)
}

/// 요청에서 고정된 수 하나 (같은 요청이면 같다).
fn pick(req: &LlmRequest) -> usize {
    let key = request_key(req, None);
    let head: String = key.chars().take(8).collect();
    usize::from_str_radix(&head, 16).unwrap_or(0)
}

/// 마지막 사용자 메시지의 입력 요약 JSON.
fn input(req: &LlmRequest) -> Value {
    req.messages
        .last()
        .and_then(|message| serde_json::from_str(&message.content).ok())
        .unwrap_or(Value::Null)
}

fn ids(input: &Value, key: &str) -> Vec<String> {
    input[key]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn valid(req: &LlmRequest) -> Value {
    let seed = pick(req);
    let input = input(req);
    if req.tier == Tier::World {
        let templates = ids(&input, "templates");
        let regions = ids(&input, "regions");
        let (Some(template), Some(region)) = (
            templates.get(seed % templates.len().max(1)),
            regions.get(seed % regions.len().max(1)),
        ) else {
            return json!({ "type": "world", "template_id": "", "region_id": "", "factions": [] });
        };
        return json!({ "type": "world", "template_id": template, "region_id": region, "factions": [] });
    }
    let me = input["proposer"].as_str().unwrap_or_default().to_owned();
    let others: Vec<String> = ids(&input, "factions")
        .into_iter()
        .filter(|id| *id != me)
        .collect();
    let target = others.get(seed % others.len().max(1)).cloned();
    let action = match (seed % 4, target) {
        (0, Some(target)) => json!({ "action": "scout", "target": target }),
        (1, Some(target)) => json!({ "action": "negotiate", "target": target }),
        (2, _) => json!({ "action": "supply", "kind": "food" }),
        _ => json!({ "action": "wait" }),
    };
    json!({ "type": "chief", "action": action })
}

fn violating(req: &LlmRequest) -> Value {
    if req.tier == Tier::World {
        json!({ "type": "world", "template_id": "meteor_strike", "region_id": "nowhere", "factions": [] })
    } else {
        json!({ "type": "chief", "action": { "action": "attack", "target": "no_such_faction" } })
    }
}
