//! 체인의 다음 흔적 지점을 주변 항목(`sign`)으로 보이게 한다.

use living_world_domain::character::{Exploration, TrailProgress};
use living_world_domain::map::Bearing;
use living_world_domain::roamer::{Attitude, Tier};
use living_world_domain::world::{TRAIL_WAYPOINTS, Trail};

use super::investigate::clues_needed;
use crate::perception::{SightKind, Sighting, Subject, Viewpoint, round_for, trail_sign_label};

/// 캐릭터에게 보이는 체인 흔적: 체인마다 다음 지점 하나, 지각 반경의 `outer_factor` 배 안일 때만.
/// 아직 드러나지 않은(단서 0, 게이지 6 전) 체인은 보이지 않는다. 완주한 체인은 더 보이지 않는다. 거리 순으로 정렬해 돌려준다.
pub fn trail_signs(
    trails: &[Trail],
    progress: &[TrailProgress],
    exploration: &Exploration,
    viewpoint: Viewpoint,
    radius_km: f64,
    outer_factor: f64,
    tracking: Option<u32>,
) -> Vec<Sighting> {
    let needed = clues_needed(tracking);
    let mut found: Vec<(f64, Sighting)> = Vec::new();
    for trail in trails {
        let clues = progress
            .iter()
            .find(|p| p.trail == trail.id)
            .map_or(0, |p| p.clues);
        if clues >= needed || clues as usize >= TRAIL_WAYPOINTS {
            continue;
        }
        // 첫 지점은 자동 발견 게이지 6 으로 드러난 뒤에만 보인다 (D-098). 단서가 있으면 이미 드러난 것이다.
        if clues == 0 && !exploration.is_exposed(&trail.id) {
            continue;
        }
        let index = clues as usize;
        let Some(point) = trail.waypoints.get(index).copied() else {
            continue;
        };
        let distance = viewpoint.point.distance(point);
        if distance > radius_km * outer_factor {
            continue;
        }
        let tier = if distance <= radius_km / 3.0 {
            Tier::Near
        } else {
            Tier::Sign
        };
        found.push((
            distance,
            Sighting {
                subject: Subject::Trail {
                    trail: trail.id.clone(),
                    index,
                },
                kind: SightKind::Sign,
                tier: Tier::Sign,
                label: trail_sign_label(index).to_owned(),
                size: None,
                attitude: Attitude::Unknown,
                bearing: Bearing::between(viewpoint.point, point),
                distance_km: round_for(tier, distance),
                trend: None,
            },
        ));
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, sighting)| sighting).collect()
}
