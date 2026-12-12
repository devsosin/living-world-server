//! 격자 칸 경로 → 꺾은선: 같은 방향 걸음을 합치고, 더 싸고 막히지 않은 직선이면 가로지른다.

use living_world_domain::map::MapPoint;

use super::constants::SMOOTHING_TOLERANCE_SECONDS;
use super::field::Field;

/// 꺾임점 목록 `[start, 칸 중심…, goal]` 을 단순화한다. 비용(초)이 늘어나는 단축은 하지 않는다.
pub(super) fn simplify(field: &Field<'_>, points: Vec<MapPoint>) -> Vec<MapPoint> {
    let points = merge_collinear(points);
    let mut result = vec![points[0]];
    let mut anchor = 0;
    while anchor + 1 < points.len() {
        let next = (anchor + 1..points.len())
            .rev()
            .find(|&candidate| shortcut_ok(field, &points[anchor..=candidate]))
            .unwrap_or(anchor + 1);
        result.push(points[next]);
        anchor = next;
    }
    result
}

/// 일직선 위의 중간점을 뺀다 (비용 변화 없음).
fn merge_collinear(points: Vec<MapPoint>) -> Vec<MapPoint> {
    let mut merged: Vec<MapPoint> = Vec::with_capacity(points.len());
    for point in points {
        while merged.len() >= 2 {
            let (a, b) = (merged[merged.len() - 2], merged[merged.len() - 1]);
            let cross = (b.x - a.x) * (point.y - b.y) - (b.y - a.y) * (point.x - b.x);
            let forward = (b.x - a.x) * (point.x - b.x) + (b.y - a.y) * (point.y - b.y) > 0.0;
            if cross.abs() < 1e-9 && forward {
                merged.pop();
            } else {
                break;
            }
        }
        merged.push(point);
    }
    merged
}

/// `chain` 의 처음→끝 직선이 막히지 않고 chain 을 따라가는 것보다 비싸지 않은가.
fn shortcut_ok(field: &Field<'_>, chain: &[MapPoint]) -> bool {
    let (first, last) = (chain[0], chain[chain.len() - 1]);
    let Some(direct) = field.segment_seconds(first, last) else {
        return false;
    };
    if chain.len() == 2 {
        return true;
    }
    let along: Option<f64> = chain
        .windows(2)
        .map(|pair| field.segment_seconds(pair[0], pair[1]))
        .sum();
    along.is_some_and(|along| direct <= along + SMOOTHING_TOLERANCE_SECONDS)
}
