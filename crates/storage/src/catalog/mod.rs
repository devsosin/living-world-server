//! 카탈로그 적용 계획: 시드 행과 저장된 행을 비교해 변경 목록을 만든다 (순수 함수, DB·메모리 구현이 함께 쓴다).

mod plan;
mod snapshot;

pub use plan::{ApplyReport, CatalogChange, ChangeOp, StoredRow, content_hash, plan, short_hash};
pub use snapshot::CatalogSnapshot;

#[cfg(test)]
mod tests;
