//! 다른 플레이어가 나에게 보이는 등급 (SRV-76, D-191). 판정 규칙은 `rules::visibility`.

use serde::{Deserialize, Serialize};

/// 한 사람이 다른 플레이어를 어떻게 보는가.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    /// 파티원: 위치와 HP/MP 를 정확히.
    Exact,
    /// 지각 반경 안의 비파티 플레이어: 이름·방위·거리(굵게)·직업명만.
    Coarse,
    /// 보이지 않는다 (반경 밖, 자기 자신).
    Hidden,
}
