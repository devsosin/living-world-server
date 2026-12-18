//! NPC 성격 데이터 (design/07 "NPC 성격 데이터와 대사 공통 규칙", SRV-479): NPC 마다의 말수·어조·말버릇·말해도 되는 배경 사실.
//! 대사 프롬프트를 만드는 재료이고 상태를 바꾸지 않는 표시용 정의다. 성격 키워드는 `NpcDef::traits` 가 맡는다.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

/// 말해도 되는 배경 사실 개수 상한 (프롬프트 길이를 지킨다).
pub const MAX_PERSONA_FACTS: usize = 8;

/// 첫마디 후보 개수 범위 (SRV-499). 둘 이상이어야 직전 대화와 다른 것을 고를 수 있다.
pub const MIN_PERSONA_OPENINGS: usize = 2;
pub const MAX_PERSONA_OPENINGS: usize = 8;

/// 화제 씨앗의 시작 위치를 첫마디와 갈라 놓는 비트 회전량.
const TOPIC_SEED_TURN: u32 = 17;

/// 인사 본문의 시작 위치를 첫마디·화제와 갈라 놓는 비트 회전량.
const BODY_SEED_TURN: u32 = 31;

/// 이번 대화의 첫마디.
pub type Opening = Pick;

/// 이번 대화의 화제 씨앗.
pub type Topic = Pick;

/// NPC 하나의 성격 데이터.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpcPersona {
    pub talkativeness: Talkativeness,
    pub tone: SpeechTone,
    /// 어조의 구체적인 모습 (예: "~다, ~라 로 끝나는 딱딱한 평어"). 방언이면 방언 이름도 여기에 쓴다.
    pub tone_note: String,
    /// 말버릇 (자주 쓰는 표현·끝맺음).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub habits: Vec<String>,
    /// 말해도 되는 배경 사실. 이 밖의 경험·소유물·사건은 지어내지 않는다.
    pub facts: Vec<String>,
    /// 대화를 여는 첫마디 후보 (인사 변주, SRV-499). 비어 있으면 변주하지 않는다. 있으면 `MIN_PERSONA_OPENINGS` 이상이고 서로 달라야 한다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub openings: Vec<String>,
    /// 인사 대사의 본문 후보 (첫마디 뒤에 오는 말). 있으면 AI 에게 주는 템플릿 인사 본문이 대화마다 이 중 하나로 돌아가서, 모델이 템플릿을 따라 해도 늘 같은 말이 되지 않는다.
    /// 비어 있으면 시작 노드 문구 그대로다. 있으면 `MIN_PERSONA_OPENINGS` 이상이고 서로 달라야 한다. 사실(이름·수치)은 시작 노드와 같아야 한다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub greeting_bodies: Vec<String>,
}

impl NpcPersona {
    /// 비어 있는 칸이 없고 사실 수가 상한 안인지 본다.
    ///
    /// # Errors
    /// 처음 발견한 문제를 설명하는 문장.
    pub fn validate(&self) -> Result<(), String> {
        if self.tone_note.trim().is_empty() {
            return Err("어조 설명이 비어 있다".to_owned());
        }
        if self.facts.is_empty() || self.facts.len() > MAX_PERSONA_FACTS {
            return Err(format!(
                "말해도 되는 사실은 1~{MAX_PERSONA_FACTS}개여야 한다"
            ));
        }
        let blank = |list: &[String]| list.iter().any(|item| item.trim().is_empty());
        if blank(&self.facts) || blank(&self.habits) {
            return Err("비어 있는 사실·말버릇이 있다".to_owned());
        }
        validate_pool(&self.openings, "첫마디")?;
        validate_pool(&self.greeting_bodies, "인사 본문")
    }

    /// `ordinal` 번째 대화(1부터)의 첫마디. NPC ID 로 시작 위치를 정하고 대화마다 한 칸씩 넘어가서, 같은 입력이면 같은 결과이고
    /// 연속한 두 대화는 항상 다른 첫마디를 쓴다 (직전 대화의 것이 `previous`). 후보가 없으면 `None`.
    pub fn opening_for(&self, npc_id: &str, ordinal: u32) -> Option<Opening> {
        pick_in_turn(&self.openings, seed_of(npc_id), ordinal)
    }

    /// `ordinal` 번째 대화의 인사 본문: 첫마디와 같은 규칙에 시작 위치만 달리한다. 후보가 없으면 `None` (시작 노드 문구 그대로).
    pub fn body_for(&self, npc_id: &str, ordinal: u32) -> Option<Pick> {
        pick_in_turn(
            &self.greeting_bodies,
            seed_of(npc_id).rotate_left(BODY_SEED_TURN),
            ordinal,
        )
    }

    /// `ordinal` 번째 대화의 화제 씨앗: 말해도 되는 배경 사실(`facts`) 중 하나. 첫마디와 같은 규칙(NPC ID 로 시작 위치, 대화마다 한 칸,
    /// 직전 대화의 것은 `previous`)이되 시작 위치를 달리해서 첫마디와 화제가 같은 박자로 도는 일이 없게 한다. 사실이 하나뿐이면 `previous` 는 없다.
    pub fn topic_for(&self, npc_id: &str, ordinal: u32) -> Option<Topic> {
        pick_in_turn(
            &self.facts,
            seed_of(npc_id).rotate_left(TOPIC_SEED_TURN),
            ordinal,
        )
    }
}

/// 후보 목록 하나가 비어 있지 않거나 (비어 있으면 쓰지 않는다는 뜻) 개수 범위 안이고 빈 칸·겹침이 없는지 본다.
fn validate_pool(pool: &[String], label: &str) -> Result<(), String> {
    if pool.is_empty() {
        return Ok(());
    }
    if !(MIN_PERSONA_OPENINGS..=MAX_PERSONA_OPENINGS).contains(&pool.len()) {
        return Err(format!(
            "{label}은 {MIN_PERSONA_OPENINGS}~{MAX_PERSONA_OPENINGS}개여야 한다"
        ));
    }
    let mut seen = HashSet::new();
    for item in pool {
        if item.trim().is_empty() || !seen.insert(item.trim()) {
            return Err(format!("{label}이 비었거나 겹친다"));
        }
    }
    Ok(())
}

/// 시작 위치용 안정 해시 (FNV-1a): 표준 해시는 버전마다 달라질 수 있어 쓰지 않는다.
fn seed_of(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// 후보 `pool` 에서 `ordinal` 번째 대화의 것을 고른다 (시작 위치 `start`, 대화마다 한 칸). 후보가 비면 `None`, 둘 이상이면 직전 것과 늘 다르다.
fn pick_in_turn(pool: &[String], start: u64, ordinal: u32) -> Option<Pick> {
    let count = u64::try_from(pool.len()).ok().filter(|n| *n > 0)?;
    let at = |n: u32| {
        let slot = start.wrapping_add(u64::from(n)) % count;
        usize::try_from(slot).unwrap_or_default()
    };
    let previous = (ordinal > 1 && count > 1).then(|| pool[at(ordinal - 1)].clone());
    Some(Pick {
        current: pool[at(ordinal)].clone(),
        previous,
    })
}

/// 이번 대화에서 고른 것과 직전 대화에서 고른 것 (첫마디 `NpcPersona::opening_for`, 화제 `NpcPersona::topic_for`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub current: String,
    /// 직전 대화가 있었고 후보가 둘 이상일 때만 있다. 항상 `current` 와 다르다.
    pub previous: Option<String>,
}

/// 말수 단계 (가설: 3단계, open-questions 224).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Talkativeness {
    /// 적음: 한 문장 안팎.
    Low,
    /// 보통: 한두 문장.
    Normal,
    /// 많음: 길게 늘어놓되 중요하지 않은 곳은 얼버무린다.
    High,
}

/// 어조 구분.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeechTone {
    /// 존댓말.
    Honorific,
    /// 반말·평어.
    Casual,
    /// 방언 (`tone_note` 에 어떤 방언인지 쓴다).
    Dialect,
}
