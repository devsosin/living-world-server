//! 이동 수단과 그 속성. 길찾기·시간 계산은 지형 배율을 상수로 박지 않고 여기서 받는다.

use living_world_domain::map::Terrain;
use serde::{Deserialize, Serialize};

use super::constants::{WALK_FOREST, WALK_HILLS, WALK_MOUNTAINS, WALK_PLAIN, WALK_SWAMP};

/// 이동 수단. PHASE 0 은 걷기뿐이다 (달리기·탈것·비행은 SRV-25).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MovementMode {
    Walk,
}

impl MovementMode {
    /// 이 이동 수단의 속성.
    pub fn profile(self) -> ModeProfile {
        match self {
            MovementMode::Walk => ModeProfile {
                speed_multiplier: 1.0,
                terrain_multiplier: walk_terrain_multiplier,
                uses_roads: true,
            },
        }
    }
}

/// 걷기: 물은 통행 불가, 나머지는 설계 배율.
fn walk_terrain_multiplier(terrain: Terrain) -> Option<f64> {
    match terrain {
        Terrain::Plain => Some(WALK_PLAIN),
        Terrain::Forest => Some(WALK_FOREST),
        Terrain::Hills => Some(WALK_HILLS),
        Terrain::Swamp => Some(WALK_SWAMP),
        Terrain::Mountains => Some(WALK_MOUNTAINS),
        Terrain::Water => None,
    }
}

/// 이동 수단의 속성: 속도 배율, 지형별 배율(None = 통행 불가), 도로 사용 여부.
#[derive(Debug, Clone, Copy)]
pub struct ModeProfile {
    /// 기본 속도에 곱하는 이동 수단 배율.
    pub speed_multiplier: f64,
    /// 지형 → 배율. `None` 이면 이 이동 수단은 그 지형을 지날 수 없다.
    pub terrain_multiplier: fn(Terrain) -> Option<f64>,
    /// 도로(차단 안 된 Route)의 도로 배율을 쓰는가. 아니면 도로도 지형으로 취급한다.
    pub uses_roads: bool,
}
