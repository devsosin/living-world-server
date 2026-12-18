//! 스냅샷 `scene`: 지금 선 곳의 장면 배경 (design/30 1절). 서버는 자산 이름만 고른다.

use serde::{Deserialize, Serialize};

/// 장면 배경. 이름은 클라이언트 `manifest.json` 이 푼다. 매니페스트에 없는 이름이면 클라이언트가 지금처럼 종류·지형으로 그린다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneView {
    /// 자산 이름 (예: `scene_terrain_forest_01`).
    pub art: String,
}
