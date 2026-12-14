//! 지점 이동 계약: 이동 수단, 꺾은선 경로, 경로 미리보기(읽기 전용 조회).

mod mode;
mod preview;
mod view;

pub use mode::{ModeSwitch, MoveMode, MoveModeReason};
pub use preview::{PathPreview, PathPreviewQuery, PathPreviewResponse};
pub use view::{PathSegment, PathView};

#[cfg(test)]
mod tests;
