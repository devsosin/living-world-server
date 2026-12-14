//! 지각 단계가 허용하는 이름: 먼 곳은 분류만, 흔적은 흔적 이름만 보인다.

use living_world_domain::roamer::{RoamerId, RoamerKind};

/// 흔적 이름. 어느 개체의 것인지는 번호로 정해져 같은 개체는 늘 같은 흔적을 남긴다.
const SIGNS: [&str; 3] = ["발자국", "연기", "꺾인 가지"];

/// 먼 곳 단계의 분류 이름 ("무리"·"사람"·"상단").
pub fn far_label(kind: RoamerKind) -> &'static str {
    match kind {
        RoamerKind::MonsterGroup => "무리",
        RoamerKind::Traveller | RoamerKind::Patrol => "사람",
        RoamerKind::Caravan => "상단",
    }
}

/// 흔적 단계의 이름.
pub fn sign_label(id: RoamerId) -> &'static str {
    SIGNS[id.0 as usize % SIGNS.len()]
}

/// 체인 흔적 지점(0 부터)의 이름. 일반 흔적과 같은 이름 목록을 쓴다.
pub fn trail_sign_label(index: usize) -> &'static str {
    SIGNS[index % SIGNS.len()]
}
