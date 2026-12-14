//! 중립·우호 개체를 만났을 때의 서술.

use living_world_domain::roamer::{Attitude, RoamerKind, Tier};
use living_world_protocol::NarrationTrigger;
use living_world_rules::perception::{SightKind, Subject};

use super::{Line, Mark, Moment, base, choose, gap_passed, words};
use crate::world::constants::{TRAVELLER_LINE_GAP_MINUTES, TRAVELLER_MEET_KM};

/// 중립·우호 개체가 가까이(가까움 단계, 1.5 km 안) 왔을 때.
pub(super) fn traveller(m: &Moment<'_>) -> Option<Line> {
    let log = &m.state.travel_log;
    m.perception.sightings.iter().find_map(|sighting| {
        let Subject::Roamer(id) = sighting.subject else {
            return None;
        };
        let kind = match sighting.kind {
            SightKind::Roamer(kind) if kind != RoamerKind::MonsterGroup => kind,
            _ => return None,
        };
        let meeting = sighting.tier == Tier::Near
            && sighting.distance_km <= TRAVELLER_MEET_KM
            && sighting.attitude != Attitude::Hostile
            && gap_passed(
                log.travellers.get(&id).copied(),
                m.at,
                TRAVELLER_LINE_GAP_MINUTES,
            );
        meeting.then(|| {
            let variant = choose(
                m,
                NarrationTrigger::TravellerSeen,
                u64::from(id.0) + kind as u64,
            );
            let text = words::traveller_meeting(&sighting.label, sighting.bearing, variant);
            let mut narration = base(NarrationTrigger::TravellerSeen, text);
            narration.variant = Some("meeting".to_owned());
            Line {
                narration,
                mark: Mark::Traveller(id),
                variant,
            }
        })
    })
}
