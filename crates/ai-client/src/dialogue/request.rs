//! NPC 대사 요청 만들기. 응답 검증은 연출 서술과 같다 (`parse_staging`: 길이 상한, 템플릿에 없는 숫자 금지).

use living_world_domain::npc::{NpcPersona, Opening, SpeechTone, Talkativeness, Topic};
use living_world_protocol::{AiLayer, RejectReason};
use llmapi::{JsonSchema, LlmRequest, Thinking};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::dialogue::check::{MAX_QUIET_SENTENCES, limit_sentences, mentions_unknown_place};
use crate::llm::{THINKING_HEADROOM_TOKENS, tier_of};
use crate::staging::check_staging;

/// 대사 프롬프트 버전 (녹화 키의 일부이므로 프롬프트가 바뀌면 올린다).
pub const PROMPT_DIALOGUE: &str = "npc-dialogue-v5";

/// 한 번의 호출에 담는 대사 줄 수 상한이자 한 대화에서 AI 가 다시 말하는 줄 수 상한. 그 뒤 줄은 템플릿 대사로 둔다 (SRV-348).
pub const MAX_DIALOGUE_LINES: usize = 4;

/// 기억 요약 전체의 글자 수 상한 (컨텍스트 길이 상한, design/08).
pub const MAX_MEMORY_CHARS: usize = 240;

/// 출력 토큰 상한.
/// 줄 하나당 출력 토큰 상한.
const TOKENS_PER_LINE: u32 = 100;

/// 대사 프롬프트의 머리말 (서버 대사를 성격에 맞게 다시 말한다).
const DIALOGUE_INTRO: &str = "너는 주어진 성격의 NPC 다. 서버가 준 대사(lines)의 뜻(이름·수치·약속)은 그대로 두고, 성격과 기억에 맞는 말투로 다시 말한다. lines 의 줄마다 같은 순서로 정확히 한 줄씩 돌려준다. 여러 줄이 같은 말(첫마디·감탄사)로 시작하지 않게 한다.";

/// 모든 NPC 공통 규칙 (design/07): 짧게, 데이터 밖 사실 금지, 숫자는 문구 그대로, 하나의 어조. `{문구}` 는 말의 종류(대사·의뢰 문구)로 바뀐다. 대사와 의뢰 제안 프롬프트가 함께 쓴다.
const COMMON_RULES: &str = "규칙:\n1. 기본은 짧게, 한두 문장으로 말한다. 말수가 많은 NPC 만 길어질 수 있다.\n2. {문구}와 NPC 정보에 없는 사실(경험·소유물·사건·장소·인물)을 지어내지 않는다. 인사치레로 없는 이야기를 덧붙이지 않는다.\n3. 숫자는 {문구}에 있는 그대로 쓴다. 새 수치·새 보상·새 약속을 만들지 않는다.\n4. 한 가지 어조만 쓴다. 사투리나 다른 말투를 섞지 않는다.";

/// 얼버무림 규칙 (말수가 많은 NPC 에게만 준다).
const RAMBLE_RULE: &str = "길게 늘어놓아도 되지만, 중요하지 않은 부분은 \"어쩌구 저쩌구…\", \"뭐 그런 얘기지\" 같은 얼버무림으로 줄인다. 숫자·장소·조건 같은 중요한 정보는 또렷하게 그대로 말하고, 얼버무림으로 정보를 가리지 않는다.";

/// 대사에 주는 입력. NPC 가 알 수 있는 것(이름·역할·성격·플레이어와의 기억)과 서버 템플릿 대사뿐이다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DialogueBrief {
    pub speaker: String,
    /// 역할 코드 (`class_instructor` 등).
    pub role: String,
    pub traits: Vec<String>,
    /// 성격 데이터 (SRV-479). 프롬프트의 NPC 별 지침을 만드는 재료이고 입력 JSON 에는 따로 싣지 않는다.
    #[serde(skip)]
    pub persona: Option<NpcPersona>,
    /// 이번 대화의 첫마디 후보와 직전 대화의 첫마디 (SRV-499, 대화의 첫 호출에만). 프롬프트 재료이고 입력 JSON 에는 싣지 않는다.
    #[serde(skip)]
    pub opening: Option<Opening>,
    /// 이번 대화의 화제 씨앗(말해도 되는 사실 하나)과 직전 대화의 화제 (대화의 첫 호출에만). 첫마디 뒤의 덧붙임이 늘 같지 않게 한다. 프롬프트 재료이고 입력 JSON 에는 싣지 않는다.
    #[serde(skip)]
    pub topic: Option<Topic>,
    /// 월드에 있는 장소 이름들. 말해도 되는 글에 없는 장소를 말한 줄을 거르는 데만 쓰고 프롬프트·입력 JSON 에는 싣지 않는다.
    #[serde(skip)]
    pub places: Vec<String>,
    /// 관계·사건 요약 (`trim_memory` 로 상한을 지킨다).
    pub memory: Vec<String>,
    /// 서버 템플릿 대사들 (한 대화의 이어지는 줄, 최대 `MAX_DIALOGUE_LINES`). 각 줄 안의 사실(이름·수치)만 쓸 수 있다.
    pub lines: Vec<String>,
}

#[derive(Deserialize)]
struct LinesBody {
    lines: Vec<String>,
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
        .system(system_prompt(brief))
        .user(serde_json::to_string(brief).unwrap_or_default())
        .json_schema(JsonSchema::new(PROMPT_DIALOGUE, schema()))
        .max_output_tokens(
            TOKENS_PER_LINE * u32::try_from(brief.lines.len().max(1)).unwrap_or(1)
                + THINKING_HEADROOM_TOKENS,
        )
        .thinking(Thinking::Low)
        .prompt_version(PROMPT_DIALOGUE)
}

/// 대사 시스템 프롬프트: 대사 머리말 + 공통 규칙 + NPC 별 지침.
fn system_prompt(brief: &DialogueBrief) -> String {
    let mut prompt = persona_prompt(DIALOGUE_INTRO, "대사", brief.persona.as_ref());
    if let Some(opening) = &brief.opening {
        prompt = format!("{prompt}\n{}", opening_guideline(opening));
    }
    if let Some(topic) = &brief.topic {
        prompt = format!("{prompt}\n{}", topic_guideline(topic));
    }
    prompt
}

/// 이번 대화의 첫마디 지침: 고른 첫마디로 열고, 직전 대화의 첫마디는 되풀이하지 않는다.
fn opening_guideline(opening: &Opening) -> String {
    let mut text = format!(
        "- 이번 대화의 첫 줄(lines 의 첫 줄)은 \"{}\" 의 뜻으로 연다. 말투에 맞게 다듬어도 되지만 다른 인사로 바꾸지 않는다.",
        opening.current
    );
    if let Some(previous) = &opening.previous {
        text.push_str(&format!(
            "\n- 직전 대화의 첫마디 \"{previous}\" 는 이번에 쓰지 않는다."
        ));
    }
    text
}

/// 이번 대화의 화제 지침: 첫마디 뒤에 덧붙이는 말은 고른 사실 하나로 잇고, 직전 대화의 화제는 되풀이하지 않는다. 템플릿 줄의 군말을 그대로 따라 하지 않아도 된다.
fn topic_guideline(topic: &Topic) -> String {
    let mut text = format!(
        "- 이번 대화에서 첫마디 뒤에 덧붙이는 말이 있다면 \"{}\" 이야기 하나로 잇는다. 이미 줄에 있는 군말을 그대로 되풀이하지 않는다.",
        topic.current
    );
    if let Some(previous) = &topic.previous {
        text.push_str(&format!(
            "\n- 직전 대화의 화제 \"{previous}\" 는 이번에 꺼내지 않는다."
        ));
    }
    text
}

/// 머리말 뒤에 공통 규칙(`subject` 는 말의 종류)과 NPC 별 지침(말수·어조·말버릇·말해도 되는 사실)을 붙인 시스템 프롬프트. 의뢰 제안 프롬프트도 같은 규칙을 쓴다.
pub(crate) fn persona_prompt(intro: &str, subject: &str, persona: Option<&NpcPersona>) -> String {
    let rules = format!("{intro}\n{}", COMMON_RULES.replace("{문구}", subject));
    let Some(persona) = persona else {
        return rules;
    };
    let length = match persona.talkativeness {
        Talkativeness::Low => "말수가 적다: 한 문장 안팎, 길어도 두 문장을 넘기지 않는다.",
        Talkativeness::Normal => {
            "말수가 보통이다: 한두 문장으로 말한다. 세 문장 이상은 쓰지 않는다."
        }
        Talkativeness::High => "말수가 많다: 평소보다 길게 말해도 된다.",
    };
    let tone = match persona.tone {
        SpeechTone::Honorific => "존댓말",
        SpeechTone::Casual => "반말·평어",
        SpeechTone::Dialect => "방언",
    };
    let mut parts = vec![format!("{rules}\n\n이 NPC 의 지침:\n- {length}")];
    if persona.talkativeness == Talkativeness::High {
        parts.push(RAMBLE_RULE.to_owned());
    }
    parts.push(format!("- 어조: {tone}. {}", persona.tone_note));
    if !persona.habits.is_empty() {
        parts.push(format!("- 말버릇: {}", persona.habits.join(" / ")));
    }
    parts.push("- 말해도 되는 것은 아래 배경 사실과 입력에 담긴 기억·문구뿐이다. 이 밖의 장소·사건·소문·인물·소유물은 꺼내지 않는다 (소문도 아래 사실에 있는 것만 말한다):".to_owned());
    parts.extend(persona.facts.iter().map(|fact| format!("  · {fact}")));
    parts.join("\n")
}

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": { "lines": { "type": "array", "items": { "type": "string" } } },
        "required": ["lines"],
        "additionalProperties": false
    })
}

/// 응답의 줄들을 템플릿 줄과 맞춰 받는다: 줄 수가 같아야 하고, 줄마다 연출 서술과 같은 검사(길이·새 숫자)에 더해
/// 말해도 되는 글(템플릿·배경 사실·기억) 밖의 월드 장소를 말하면 버린다. 말수가 많지 않은 NPC 의 줄은 `MAX_QUIET_SENTENCES` 문장까지만 남기고 자른다.
/// 검사에 걸린 줄은 `None`(템플릿 대사 유지)이고, 쓸 수 있는 줄이 하나도 없으면 거절이다.
///
/// # Errors
/// JSON 이 아니거나 줄 수가 다르거나 쓸 수 있는 줄이 없으면 `SchemaInvalid`.
pub fn parse_dialogue_lines(
    brief: &DialogueBrief,
    raw: &str,
) -> Result<Vec<Option<String>>, RejectReason> {
    let body: LinesBody = serde_json::from_str(raw).map_err(|_| RejectReason::SchemaInvalid)?;
    if body.lines.len() != brief.lines.len() {
        return Err(RejectReason::SchemaInvalid);
    }
    let quiet = brief
        .persona
        .as_ref()
        .is_none_or(|persona| persona.talkativeness != Talkativeness::High);
    let allowed = allowed_text(brief);
    let accepted: Vec<Option<String>> = brief
        .lines
        .iter()
        .zip(&body.lines)
        .map(|(template, line)| {
            check_staging(template, line).ok()?;
            let line = line.trim();
            if mentions_unknown_place(line, &allowed, &brief.places) {
                return None;
            }
            let line = if quiet {
                limit_sentences(line, MAX_QUIET_SENTENCES)
            } else {
                line
            };
            Some(line.to_owned())
        })
        .collect();
    if accepted.iter().all(Option::is_none) {
        return Err(RejectReason::SchemaInvalid);
    }
    Ok(accepted)
}

/// 이 NPC 가 말해도 되는 글 전체: 서버 템플릿 줄·배경 사실·기억·화제 씨앗·이름.
fn allowed_text(brief: &DialogueBrief) -> String {
    let facts = brief.persona.iter().flat_map(|persona| &persona.facts);
    let seeds = brief.topic.iter().map(|topic| &topic.current);
    let mut text = brief.speaker.clone();
    for part in brief
        .lines
        .iter()
        .chain(&brief.memory)
        .chain(facts)
        .chain(seeds)
    {
        text.push('\n');
        text.push_str(part);
    }
    text
}
