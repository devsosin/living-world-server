//! 스탯 배분 미리보기: `GET /worlds/{world_id}/allocation_preview` (읽기 전용, design/33 "포인트 배분").
//!
//! 배분은 1포인트씩이라(v0.5) 스탯마다 "+1 하면 능력치 6종이 어떻게 되는가"를 준다. 식은 서버 한 곳
//! (`rules::attributes`)에만 있고 클라이언트는 이 값을 그대로 보여 준다.

use living_world_domain::attributes::AttributeChange;
use living_world_domain::stats::StatId;
use serde::{Deserialize, Serialize};

use crate::version::StateVersion;

/// 한 스탯에 1포인트를 쓰면: 능력치 6종(표시 순서, 안 바뀌는 것 포함)의 전후 값.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatAllocationPreview {
    pub stat: StatId,
    pub attributes: Vec<AttributeChange>,
}

/// 성공 본문. 조회라 상태를 바꾸지 않으며 `state_version` 은 읽은 시점의 값 그대로다.
/// 미배분 포인트가 0 이어도 같은 값을 준다 (`unspent_points` 로 가능 여부를 본다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllocationPreview {
    pub unspent_points: u32,
    pub stats: Vec<StatAllocationPreview>,
    pub state_version: StateVersion,
}
