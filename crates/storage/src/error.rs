//! 저장소 계층 오류.

use living_world_protocol::JobId;
use sqlx::migrate::MigrateError;

/// 저장소 계층 오류.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("작업을 찾을 수 없습니다: {0:?}")]
    JobNotFound(JobId),
    #[error("데이터베이스 오류: {0}")]
    Database(String),
    #[error("저장된 데이터가 올바르지 않습니다: {0}")]
    Corrupt(String),
}

impl From<sqlx::Error> for StorageError {
    fn from(error: sqlx::Error) -> StorageError {
        StorageError::Database(error.to_string())
    }
}

impl From<MigrateError> for StorageError {
    fn from(error: MigrateError) -> StorageError {
        StorageError::Database(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_message_is_korean() {
        let e = StorageError::JobNotFound(JobId(3));
        assert!(e.to_string().contains("작업을 찾을 수 없습니다"));
    }
}
