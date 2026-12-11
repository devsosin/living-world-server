//! 버전·순번·멱등 키 newtype.

use serde::{Deserialize, Serialize};

/// 계약 버전. 필드·값 삭제나 의미 변경 때만 올린다 (crate 문서의 버전 규칙).
pub const PROTOCOL_VERSION: u32 = 1;

/// 월드 `state_version`: 확정된 상태 변경마다 1 씩 오른다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StateVersion(pub u64);

/// 월드 이벤트 순번 (재접속 때 마지막으로 받은 `seq` 를 보낸다).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EventSeq(pub u64);

/// 클라이언트가 요청마다 정하는 멱등 키.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct IdempotencyKey(pub String);
