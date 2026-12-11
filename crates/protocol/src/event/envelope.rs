//! 이벤트 봉투.

use serde::{Deserialize, Serialize};

use super::payload::EventBody;
use crate::version::{EventSeq, StateVersion};

/// WebSocket 메시지: `{seq, kind, payload, state_version, text}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldEvent {
    pub seq: EventSeq,
    pub state_version: StateVersion,
    /// 서버 템플릿으로 만든 서술 문장 (AI 서술이 아니다).
    pub text: String,
    #[serde(flatten)]
    pub body: EventBody,
}
