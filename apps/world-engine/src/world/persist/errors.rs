//! 영속 계층 오류.

use living_world_storage::StorageError;
use thiserror::Error;

/// 저장·복원 오류.
#[derive(Debug, Error)]
pub enum PersistError {
    #[error("저장소 오류: {0}")]
    Storage(#[from] StorageError),
    #[error("저장된 월드를 복원할 수 없다: {0}")]
    Corrupt(String),
}
