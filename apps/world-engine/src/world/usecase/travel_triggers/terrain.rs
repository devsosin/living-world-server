//! 지형이 바뀔 때의 서술.

use living_world_protocol::NarrationTrigger;

use super::{Line, Mark, Moment, base, choose, gap_passed, words};
use crate::world::constants::TERRAIN_LINE_GAP_MINUTES;

/// 지나는 칸의 지형이 이미 말한 지형과 다를 때.
pub(super) fn terrain(m: &Moment<'_>) -> Option<Line> {
    let terrain = m.state.map.terrain.terrain_at(m.point)?;
    let log = &m.state.travel_log;
    let last = log.last_by_trigger.get(&NarrationTrigger::TerrainChange);
    if log.walk.announced_terrain == Some(terrain)
        || !gap_passed(last.copied(), m.at, TERRAIN_LINE_GAP_MINUTES)
    {
        return None;
    }
    let variant = choose(m, NarrationTrigger::TerrainChange, 0);
    let mut narration = base(
        NarrationTrigger::TerrainChange,
        words::terrain_change(terrain, variant).to_owned(),
    );
    narration.terrain = Some(terrain);
    Some(Line {
        narration,
        mark: Mark::Terrain(terrain),
        variant,
    })
}
