//! 경로 미리보기: `GET /worlds/{world_id}/path_preview?x=&y=&mode=` (읽기 전용).

use living_world_domain::map::MapPoint;
use serde::{Deserialize, Serialize};

use super::mode::MoveMode;
use super::view::PathView;
use crate::error::ApiError;
use crate::version::StateVersion;

/// 쿼리 문자열: `x`, `y`(목적지, 0~100) 와 선택 `mode`(없으면 `walk`). 출발은 현재 위치다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PathPreviewQuery {
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub mode: MoveMode,
}

impl PathPreviewQuery {
    /// 목적지 좌표.
    pub fn target(&self) -> MapPoint {
        MapPoint {
            x: self.x,
            y: self.y,
        }
    }
}

/// 성공 본문. 조회라 상태를 바꾸지 않으며 `state_version` 은 읽은 시점의 값 그대로다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PathPreview {
    pub path: PathView,
    pub state_version: StateVersion,
}

/// 응답 본문: `status` 로 구분한다 (`ok` 는 200, `rejected` 는 422 `UNREACHABLE` 등).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PathPreviewResponse {
    Ok(PathPreview),
    Rejected(ApiError),
}
