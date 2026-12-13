//! 사건 식별자.

use serde::{Deserialize, Serialize};

/// 월드 사건 ID (예: `"evt_12"`). JSON 에서는 평범한 문자열이다.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WorldEventId(pub String);
