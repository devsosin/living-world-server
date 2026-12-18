//! 정적 데이터가 문자열 키로 참조하는 식별자 newtype.

use serde::{Deserialize, Serialize};

/// 문자열 식별자 newtype 을 만든다. JSON 에서는 평범한 문자열로 보인다.
macro_rules! string_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            /// 문자열에서 식별자를 만든다.
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }
        }
    };
}

string_id! {
    /// 계정 식별자. 로그인 방식(게스트·이메일·소셜)과 무관한 불투명 값이라 어떤 공급자도 같은 계정에 연결할 수 있다.
    AccountId
}

string_id! {
    /// 지역 식별자 (예: `north_woods`).
    RegionId
}

string_id! {
    /// 세력 식별자 (예: `arden_kingdom`).
    FactionId
}

string_id! {
    /// 월드 사건 식별자 (예: `evt_12`).
    EventId
}

string_id! {
    /// 사건 템플릿 식별자 (예: `orc_food_shortage`).
    EventTemplateId
}

string_id! {
    /// 장소(노드) 식별자 (예: `gate`).
    LocationId
}

string_id! {
    /// 경로(간선) 식별자.
    RouteId
}

string_id! {
    /// 몬스터 종 식별자.
    MonsterSpeciesId
}

string_id! {
    /// 조우 테이블 식별자.
    EncounterTableId
}

string_id! {
    /// 흔적 체인 식별자 (예: `trail_mine`).
    TrailId
}

string_id! {
    /// 던전 식별자 (예: `abandoned_mine`).
    DungeonId
}

string_id! {
    /// 던전 방 식별자 (던전 안에서 유일, 예: `room_3`).
    RoomId
}

string_id! {
    /// 스킬 식별자.
    SkillId
}

string_id! {
    /// 아이템 종류 식별자.
    ItemId
}

string_id! {
    /// 주요 NPC 식별자 (예: `gate_captain`).
    NpcId
}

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
