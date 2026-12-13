//! 지나는 장소 서술.

use living_world_domain::map::Bearing;
use living_world_protocol::NarrationTrigger;

use super::{Line, Mark, Moment, base, choose, words};
use crate::world::constants::LANDMARK_PASS_KM;

/// 지나는 장소 (출발지·목적지 근처는 이동 서술이 따로 있어 뺀다). 이동당 장소마다 1회.
pub(super) fn landmark(m: &Moment<'_>) -> Option<Line> {
    let start = m.travel.path.points.first().copied()?;
    let end = m.travel.destination();
    let location = m
        .state
        .map
        .locations
        .iter()
        .filter(|l| !m.state.travel_log.walk.landmarks.contains(&l.id))
        .filter(|l| l.point.distance(start) > LANDMARK_PASS_KM)
        .filter(|l| l.point.distance(end) > LANDMARK_PASS_KM)
        .filter(|l| l.point.distance(m.point) <= LANDMARK_PASS_KM)
        .min_by(|a, b| {
            a.point
                .distance(m.point)
                .total_cmp(&b.point.distance(m.point))
        })?;
    let variant = choose(m, NarrationTrigger::LandmarkPassed, 0);
    let bearing = Bearing::between(m.point, location.point);
    let mut narration = base(
        NarrationTrigger::LandmarkPassed,
        words::landmark_passed(&location.name, bearing, variant),
    );
    narration.location_id = Some(location.id.clone());
    Some(Line {
        narration,
        mark: Mark::Landmark(location.id.clone()),
        variant,
    })
}
