//! 진행 방향 앞쪽 몬스터 흔적 서술.

use living_world_domain::roamer::Tier;
use living_world_protocol::NarrationTrigger;
use living_world_rules::perception::Subject;

use super::{Line, Mark, Moment, base, choose, gap_passed, words};
use crate::world::constants::{SIGN_AHEAD_TURNS, SIGN_LINE_GAP_MINUTES};

/// 진행 방향 앞쪽(±45°)의 몬스터 흔적. 방위만 말한다. 체인 흔적 지점은 조사로 드러내는 것이라 말하지 않는다.
pub(super) fn sign(m: &Moment<'_>) -> Option<Line> {
    let last = m
        .state
        .travel_log
        .last_by_trigger
        .get(&NarrationTrigger::SignAhead);
    let heading = m.heading?;
    if !gap_passed(last.copied(), m.at, SIGN_LINE_GAP_MINUTES) {
        return None;
    }
    let sighting = m.perception.sightings.iter().find(|s| {
        matches!(s.subject, Subject::Roamer(_))
            && s.tier == Tier::Sign
            && heading.turns_between(s.bearing) <= SIGN_AHEAD_TURNS
    })?;
    let variant = choose(m, NarrationTrigger::SignAhead, 0);
    let text = words::sign_ahead(&sighting.label, sighting.bearing, variant);
    Some(Line {
        narration: base(NarrationTrigger::SignAhead, text),
        mark: Mark::Sign,
        variant,
    })
}
