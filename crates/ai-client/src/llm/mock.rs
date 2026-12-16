//! 결정적 모의 LLM (`AI_MODE=mock`, D-102): 같은 요청이면 같은 응답을 주고, 오류·지연·형식 오류·규칙 위반을 주입할 수 있다.
//! 응답은 제안 스키마에 맞는 JSON 이다 (입력 요약 JSON 에서 세력·지역·템플릿 ID 를 읽어 고른다).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use llmapi::{
    FinishReason, LlmClient, LlmError, LlmRequest, LlmResponse, ModelId, Provider, Tier, Usage,
    request_key,
};
use serde_json::{Value, json};
use tokio::time::sleep;

use crate::dialogue::PROMPT_DIALOGUE;
use crate::quest::PROMPT_QUEST;
use crate::staging::PROMPT_STAGING;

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
    /// 받은 호출 수 (복제본과 공유한다: 시험이 호출이 몇 번인지 센다).
    calls: Arc<AtomicUsize>,
}

impl MockLlm {
    pub fn new(behavior: MockBehavior) -> MockLlm {
        MockLlm {
            behavior,
            calls: Arc::default(),
        }
    }

    /// 지금까지 받은 호출 수.
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::Relaxed)
    }
}

#[async_trait::async_trait]
impl LlmClient for MockLlm {
    async fn complete(&self, req: LlmRequest) -> Result<LlmResponse, LlmError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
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
            cache_write_tokens: 0,
        },
        text,
        latency: Duration::ZERO,
        tier: req.tier,
        provider: Provider::OpenAi,
        model: ModelId::new("mock"),
        response_id: None,
        finish_reason: FinishReason::Stop,
        prompt_version: req.prompt_version.clone(),
        fallback: None,
    }
}

fn valid(req: &LlmRequest) -> Value {
    if is_quest(req) {
        return quest(req, false);
    }
    if is_dialogue(req) {
        return dialogue(req, false);
    }
    if is_staging(req) {
        return staging(req, false);
    }
    let seed = pick(req);
    let input = input(req);
    if req.tier == Tier::World {
        let options = input["options"].as_array().cloned().unwrap_or_default();
        let Some(option) = options.get(seed % options.len().max(1)) else {
            return json!({ "type": "world", "template_id": "", "region_id": "", "factions": [] });
        };
        let regions = ids(option, "regions");
        let region = regions
            .get((seed / 7) % regions.len().max(1))
            .cloned()
            .unwrap_or_default();
        return json!({ "type": "world", "template_id": option["template"], "region_id": region, "factions": [] });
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
    if is_quest(req) {
        return quest(req, true);
    }
    if is_dialogue(req) {
        return dialogue(req, true);
    }
    if is_staging(req) {
        return staging(req, true);
    }
    if req.tier == Tier::World {
        json!({ "type": "world", "template_id": "meteor_strike", "region_id": "nowhere", "factions": [] })
    } else {
        json!({ "type": "chief", "action": { "action": "attack", "target": "no_such_faction" } })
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
                .filter_map(|v| v.as_str().or_else(|| v["id"].as_str()).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// 연출 서술 요청인가 (프롬프트 버전으로 안다).
fn is_staging(req: &LlmRequest) -> bool {
    matches!(req.prompt_version.as_deref(), Some(PROMPT_STAGING))
}

/// 연출 서술 응답: 템플릿 문장(입력 `text`)에 결정적으로 고른 맺음말을 붙인다. `invent` 면 새 수치를 지어낸다.
fn staging(req: &LlmRequest, invent: bool) -> Value {
    const ENDINGS: [&str; 3] = [
        "소문이 빠르게 퍼진다.",
        "사람들의 시선이 그쪽으로 쏠린다.",
        "바람이 한층 차가워진다.",
    ];
    let text = input(req)["text"].as_str().unwrap_or_default().to_owned();
    let tail = if invent {
        "병사 9999명이 더 나타났다."
    } else {
        ENDINGS[pick(req) % ENDINGS.len()]
    };
    json!({ "text": format!("{text} {tail}") })
}

/// NPC 대사 요청인가 (줄 목록 `lines` 를 받아 같은 길이의 `lines` 를 돌려준다).
fn is_dialogue(req: &LlmRequest) -> bool {
    req.prompt_version.as_deref() == Some(PROMPT_DIALOGUE)
}

/// NPC 대사 응답: 줄마다 템플릿 문장에 결정적으로 고른 맺음말을 붙인다. `invent` 면 새 수치를 지어낸다.
fn dialogue(req: &LlmRequest, invent: bool) -> Value {
    const ENDINGS: [&str; 3] = ["그렇지.", "알겠나?", "잊지 말게."];
    let lines: Vec<String> = input(req)["lines"]
        .as_array()
        .map(|lines| lines.iter().filter_map(Value::as_str).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(n, line)| {
            let tail = if invent {
                "병사 9999명이 더 나타났다."
            } else {
                ENDINGS[(pick(req) + n) % ENDINGS.len()]
            };
            format!("{line} {tail}")
        })
        .collect();
    json!({ "lines": lines })
}

/// 의뢰 제안 요청인가.
fn is_quest(req: &LlmRequest) -> bool {
    req.prompt_version.as_deref() == Some(PROMPT_QUEST)
}

/// 의뢰 제안 응답: 후보 중 하나를 결정적으로 골라 템플릿 문구에 맺음말을 붙인다. `invent` 면 후보에 없는 템플릿을 낸다.
fn quest(req: &LlmRequest, invent: bool) -> Value {
    if invent {
        return json!({ "template_id": "free_gold", "text": "공짜 골드를 주마." });
    }
    let options = input(req)["options"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let Some(option) = options.get(pick(req) % options.len().max(1)) else {
        return json!({ "template_id": "", "text": "" });
    };
    let offer = option["offer"].as_str().unwrap_or_default();
    json!({ "template_id": option["template_id"], "text": format!("{offer} 서두를 필요는 없다.") })
}
