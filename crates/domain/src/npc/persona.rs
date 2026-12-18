//! NPC 성격 데이터 (design/07 "NPC 성격 데이터와 대사 공통 규칙", SRV-479): NPC 마다의 말수·어조·말버릇·말해도 되는 배경 사실.
//! 대사 프롬프트를 만드는 재료이고 상태를 바꾸지 않는 표시용 정의다. 성격 키워드는 `NpcDef::traits` 가 맡는다.

use serde::{Deserialize, Serialize};

/// 말해도 되는 배경 사실 개수 상한 (프롬프트 길이를 지킨다).
pub const MAX_PERSONA_FACTS: usize = 8;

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
        Ok(())
    }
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
