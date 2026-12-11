//! 저장소: DB, outbox, 작업 큐. (아직 DB 코드 없음)

use living_world_protocol::JobId;

/// 저장소 계층 오류.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("작업을 찾을 수 없습니다: {0:?}")]
    JobNotFound(JobId),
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
