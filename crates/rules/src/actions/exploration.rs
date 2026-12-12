//! 전투 밖 후보: 이동과 열람.

use living_world_domain::ids::LocationId;
use living_world_domain::map::GameMap;
use living_world_domain::time::SECONDS_PER_MINUTE;

use super::types::{ActionOption, InfoView};
use crate::movement::{Stop, resume_options, route_seconds};

/// `from` 에서 갈 수 있는(차단되지 않은) 인접 장소. 지도의 경로 순서를 따른다.
pub(super) fn move_options<'a>(
    map: &'a GameMap,
    from: &'a LocationId,
) -> impl Iterator<Item = ActionOption> + 'a {
    map.neighbors(from)
        .filter(|(route, _)| !route.blocked)
        .map(|(route, to)| ActionOption::Move {
            route: route.id.clone(),
            to: to.clone(),
            duration_minutes: minutes_ceil(route_seconds(map, route).unwrap_or(0)),
        })
}

/// 게임 초 → 게임 분 (올림).
fn minutes_ceil(seconds: u64) -> u32 {
    seconds.div_ceil(SECONDS_PER_MINUTE) as u32
}

/// 언제나 열람할 수 있는 화면.
pub(super) fn info_views() -> [ActionOption; 4] {
    [
        ActionOption::View(InfoView::Map),
        ActionOption::View(InfoView::Inventory),
        ActionOption::View(InfoView::Army),
        ActionOption::View(InfoView::Log),
    ]
}

/// 경로 위 정지 지점에서 갈 수 있는 양 끝 노드 (`to` 쪽, `from` 쪽 순서, 남은 시간 올림).
pub(super) fn stopped_options(
    map: &GameMap,
    stop: &Stop<'_>,
) -> impl Iterator<Item = ActionOption> {
    let route = stop.route.clone();
    resume_options(map, stop)
        .into_iter()
        .map(move |(end, duration_minutes)| ActionOption::Move {
            route: route.clone(),
            to: end,
            duration_minutes,
        })
}
