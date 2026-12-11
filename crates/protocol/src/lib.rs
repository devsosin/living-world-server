//! 프로세스 간 계약: Command / Job / Result / Event.

use living_world_domain::EntityId;
use serde::{Deserialize, Serialize};

/// 작업을 식별하는 ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JobId(pub u64);

/// 작업이 다루는 대상 개체 참조.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobTarget {
    pub job: JobId,
    pub entity: EntityId,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_target_roundtrips_through_json() {
        let t = JobTarget {
            job: JobId(1),
            entity: EntityId(2),
        };
        let json = serde_json::to_string(&t).unwrap();
        assert_eq!(serde_json::from_str::<JobTarget>(&json).unwrap(), t);
    }
}
