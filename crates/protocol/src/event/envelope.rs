//! 이벤트 봉투.

use serde::{Deserialize, Serialize};

use super::payload::EventBody;
use crate::ai::EventStaging;
use crate::version::{EventSeq, StateVersion};

/// WebSocket 메시지: `{seq, kind, payload, state_version, text}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldEvent {
    pub seq: EventSeq,
    pub state_version: StateVersion,
    /// 서버 템플릿으로 만든 서술 문장 (AI 서술이 아니다).
    pub text: String,
    /// 연출 서술 (PHASE 3, 필드명은 이벤트 종류 `narration` 과 겹치지 않게 `staging`). 서버가 템플릿 문장으로 채우고 AI 가 켜지면 `source: "ai"` 일 수 있다. 옛 서버는 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staging: Option<EventStaging>,
    #[serde(flatten)]
    pub body: EventBody,
}
