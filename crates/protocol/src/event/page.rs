//! 최근 이벤트 조회(`GET /worlds/{world_id}/events`)의 쿼리와 응답. 읽기 전용이다.

use serde::{Deserialize, Serialize};

use super::envelope::WorldEvent;
use crate::version::{EventSeq, StateVersion};

/// 쿼리 문자열: `limit`(기본 50, 최대 200)과 선택 `before_seq`(이 순번보다 오래된 것만).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventsQuery {
    pub limit: Option<u32>,
    pub before_seq: Option<EventSeq>,
}

/// 응답 본문: 최신순 이벤트 봉투 배열. 상태를 바꾸지 않으며 `state_version` 은 읽은 시점의 값이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventsPage {
    /// 최신순(`seq` 내림차순).
    pub events: Vec<WorldEvent>,
    /// 더 오래된 이벤트가 남아 있으면 다음 쪽의 `before_seq`(이 쪽 가장 오래된 `seq`), 없으면 `null`.
    pub next_before_seq: Option<EventSeq>,
    pub state_version: StateVersion,
}
