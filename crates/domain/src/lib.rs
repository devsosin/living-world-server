//! 도메인 모델: 개체, 월드 상태, 이벤트 타입.

pub mod character;
pub mod constants;
pub mod ids;
pub mod item;
pub mod map;
pub mod monster;
pub mod stats;
pub mod time;
pub mod unit;
pub mod world;

use serde::{Deserialize, Serialize};

/// 월드 안의 개체를 가리키는 식별자.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EntityId(pub u64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_id_roundtrips_through_json() {
        let id = EntityId(7);
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(serde_json::from_str::<EntityId>(&json).unwrap(), id);
    }
}
