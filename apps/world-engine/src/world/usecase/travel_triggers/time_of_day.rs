//! 시간대가 바뀔 때의 서술.

use living_world_protocol::NarrationTrigger;
use living_world_rules::perception::DayPhase;

use super::{Line, Mark, Moment, base, choose, words};

/// 시간대가 바뀌었을 때 (같은 시간대 문장은 하루 1회).
pub(super) fn time_of_day(m: &Moment<'_>) -> Option<Line> {
    let walk = &m.state.travel_log.walk;
    let phase = DayPhase::at(m.at);
    let day = m.at.0 / (24 * 3_600);
    if walk.announced_phase == Some(phase)
        || m.state.travel_log.phase_days.get(&phase) == Some(&day)
    {
        return None;
    }
    let variant = choose(m, NarrationTrigger::TimeOfDay, 0);
    Some(Line {
        narration: base(
            NarrationTrigger::TimeOfDay,
            words::time_of_day(phase, variant).to_owned(),
        ),
        mark: Mark::Phase(phase, day),
        variant,
    })
}
