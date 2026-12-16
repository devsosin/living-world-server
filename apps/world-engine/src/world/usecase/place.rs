//! 전투가 벌어진 곳: 캐릭터의 지금 지도 좌표와 그 지점의 지역 이름 (전투 로그의 "어디서" 줄).

use living_world_protocol::BattlePlace;
use living_world_rules::movement::resting_point;

use crate::world::types::WorldState;

/// 멈춰 선 좌표(노드·지점·경로 위 정지)의 좌표와 지역. 좌표를 알 수 없으면 `None`.
pub(super) fn battle_place(state: &WorldState) -> Option<BattlePlace> {
    let point = resting_point(&state.map, &state.character.position)?;
    Some(BattlePlace {
        x: point.x,
        y: point.y,
        region: state.map.region_at(point).map(|region| region.name.clone()),
    })
}

/// 로그 한 줄: `장소: 북쪽 숲 지역 (30.0, 64.0)`.
pub(super) fn line(place: &BattlePlace) -> String {
    let region = place
        .region
        .as_deref()
        .map_or_else(String::new, |name| format!("{name} "));
    format!("장소: {region}({:.1}, {:.1})", place.x, place.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_names_the_region_and_the_coordinates() {
        let place = BattlePlace {
            x: 30.0,
            y: 64.5,
            region: Some("북쪽 숲".to_owned()),
        };
        assert_eq!(line(&place), "장소: 북쪽 숲 (30.0, 64.5)");
        let bare = BattlePlace {
            region: None,
            ..place
        };
        assert_eq!(line(&bare), "장소: (30.0, 64.5)");
    }
}
