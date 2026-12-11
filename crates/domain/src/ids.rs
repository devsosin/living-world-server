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
    /// 지역 식별자 (예: `north_woods`).
    RegionId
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
    /// 스킬 식별자.
    SkillId
}

string_id! {
    /// 아이템 종류 식별자.
    ItemId
}
