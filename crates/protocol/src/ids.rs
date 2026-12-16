//! PHASE 2 문자열 식별자. JSON 에서는 평범한 문자열이다.

use serde::{Deserialize, Serialize};

/// 문자열 식별자 newtype 을 만든다.
macro_rules! wire_id {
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

wire_id! {
    /// 던전 ID (예: `abandoned_mine`).
    DungeonId
}

wire_id! {
    /// 던전 방 ID (예: `room_3`).
    RoomId
}

wire_id! {
    /// 흔적 체인 ID.
    TrailId
}

wire_id! {
    /// 발견한 숨은 장소 ID.
    PlaceId
}

wire_id! {
    /// 상점 ID.
    ShopId
}

wire_id! {
    /// 주점 ID.
    TavernId
}

wire_id! {
    /// 주점 용병 후보 ID.
    CandidateId
}
