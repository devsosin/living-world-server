//! 컴팩트 전투 델타 (SRV-158): 큰 전투(1000 vs 1000)에서 틱마다 전 유닛을 JSON 객체로 보내는 대신,
//! 직전 프레임에서 **바뀐 유닛만** 숫자 배열로 보낸다. 같은 틱의 `battle_frame` 과 같은 정보를 담지만
//! 행동 후보(`available_actions`)는 싣지 않는다.
//!
//! - 유닛은 `BattleStartInfo.units` 안의 위치(`slot`, 0 부터)로 가리킨다 (`UnitSlots`).
//! - 좌표는 정수 (소수 둘째 자리까지 ×100: `850` = 8.50).
//! - 한 유닛은 `[slot, x, y, hp, mp, state]`, 재사용 대기가 바뀐 유닛은 `cd` 에 `[slot, [{skill, ticks}…]]`
//!   (비면 대기 끝).
//! - 첫 델타(또는 재접속)는 모든 유닛을 담지 않고, 클라이언트가 `battle_snapshot` 을 기준으로 삼는다.
//!   놓친 틱이 있으면 다음 스냅샷으로 다시 맞춘다.

use std::collections::HashMap;

use living_world_domain::EntityId;
use serde::{Deserialize, Serialize};

use super::frame::{Cooldown, FrameEvent};
use super::id::BattleId;

/// 위치를 정수로 바꿀 때 곱하는 배수 (소수 둘째 자리).
pub const DELTA_POSITION_SCALE: f64 = 100.0;

/// 바뀐 유닛 하나: `[slot, x, y, hp, mp, state]`. `state` 는 [`UnitState::code`](super::frame::UnitState::code).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeltaUnit(pub u32, pub i32, pub i32, pub u32, pub u32, pub u8);

/// 재사용 대기가 바뀐 유닛: `[slot, [{skill, ticks}…]]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeltaCooldowns(pub u32, pub Vec<Cooldown>);

/// `{"kind": "battle_delta", ...}` 의 본문. 직전 프레임·델타를 기준으로 바뀐 것만 담는다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleDelta {
    pub battle_id: BattleId,
    pub tick: u32,
    /// 위치·HP·MP·상태가 바뀐 유닛만.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub units: Vec<DeltaUnit>,
    /// 재사용 대기가 바뀐 유닛만.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cd: Vec<DeltaCooldowns>,
    /// 이벤트가 없으면 생략한다 (`battle_frame` 과 같은 형식).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<FrameEvent>,
}

/// 유닛 ID → `BattleStartInfo.units` 안의 위치.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnitSlots {
    slots: HashMap<EntityId, u32>,
}

impl UnitSlots {
    /// 시작 정보의 유닛 순서대로 0, 1, 2…
    pub fn new(ids: impl IntoIterator<Item = EntityId>) -> UnitSlots {
        let slots = ids
            .into_iter()
            .enumerate()
            .map(|(slot, id)| (id, slot as u32))
            .collect();
        UnitSlots { slots }
    }

    pub fn slot(&self, id: EntityId) -> Option<u32> {
        self.slots.get(&id).copied()
    }
}
