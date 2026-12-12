//! 길찾기 진입점: 출발 지점·목적지 지점 → 꺾은선 경로와 구간별 시간.

use living_world_domain::map::{GameMap, MapPoint};

use super::astar::find_cells;
use super::errors::PathError;
use super::field::Field;
use super::mode::{ModeProfile, MovementMode};
use super::path::{TravelPath, TravelSegment};
use super::smooth::simplify;

/// `mode` 의 기본 속성으로 길을 찾는다. 도로(차단 안 된 Route)는 지형보다 빠르다.
///
/// # Errors
/// 범위 밖·통행 불가 지점이면 `OutOfBounds`/`Impassable`, 길이 없으면 `Unreachable`.
pub fn find_path(
    map: &GameMap,
    mode: MovementMode,
    from: MapPoint,
    to: MapPoint,
) -> Result<TravelPath, PathError> {
    find_path_with(map, mode, mode.profile(), from, to)
}

/// `find_path` 와 같지만 속성(속도 배율·지형 규칙)을 직접 넘긴다 (이동 수단 이음새, 테스트).
///
/// # Errors
/// `find_path` 와 같다.
pub fn find_path_with(
    map: &GameMap,
    mode: MovementMode,
    profile: ModeProfile,
    from: MapPoint,
    to: MapPoint,
) -> Result<TravelPath, PathError> {
    let field = Field::new(map, profile);
    let start = checked_cell(&field, from)?;
    let goal = checked_cell(&field, to)?;
    let cells = find_cells(&field, start, goal).ok_or(PathError::Unreachable)?;

    let mut points = vec![from];
    points.extend(
        cells
            .iter()
            .map(|&(cx, cy)| MapPoint {
                x: f64::from(cx) + 0.5,
                y: f64::from(cy) + 0.5,
            })
            .skip(1)
            .take(cells.len().saturating_sub(2)),
    );
    if from != to {
        points.push(to);
    }
    let points = simplify(&field, points);

    let segments = points
        .windows(2)
        .map(|pair| segment(&field, pair[0], pair[1]))
        .collect::<Option<Vec<_>>>()
        .ok_or(PathError::Unreachable)?;
    Ok(TravelPath {
        mode,
        points,
        segments,
    })
}

fn checked_cell(field: &Field<'_>, point: MapPoint) -> Result<(u32, u32), PathError> {
    let (cx, cy) = field.cell_of(point).ok_or(PathError::OutOfBounds(point))?;
    field
        .speed_kmh(cx, cy)
        .ok_or(PathError::Impassable(point))?;
    Ok((cx, cy))
}

fn segment(field: &Field<'_>, from: MapPoint, to: MapPoint) -> Option<TravelSegment> {
    let distance_km = from.distance(to);
    let seconds = field.segment_seconds(from, to)?;
    Some(TravelSegment {
        distance_km,
        seconds: seconds.round() as u64,
    })
}
