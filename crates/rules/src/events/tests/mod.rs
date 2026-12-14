//! 사건 규칙: 전이 불변 조건, 기여, 시작 조건, 오크 분쟁 연쇄가 규칙만으로 끝까지 가는지.

mod chain;
mod spawn;
mod transition;

use living_world_domain::EntityId;
use living_world_domain::event::{WorldEvent, template};
use living_world_domain::ids::{EventId, FactionId, RegionId};
use living_world_domain::time::GameTime;

use super::*;

pub(super) const HOUR: u64 = 3600;

pub(super) const WHO: EntityId = EntityId(1);

pub(super) fn event(template_id: &str, now: u64) -> WorldEvent {
    let template = template(template_id).unwrap();
    let mut event = open(
        template,
        EventId::new("evt_1"),
        RegionId::new("gray_borderlands"),
        vec![FactionId::new("redfang_orcs")],
        GameTime(now),
        None,
        0,
    );
    activate(&mut event).unwrap();
    event
}
