//! 전투 밖 후보: 이동과 열람.

use living_world_domain::ids::LocationId;
use living_world_domain::map::GameMap;

use super::types::{ActionOption, InfoView};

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
            duration_minutes: route.duration_minutes,
        })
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
