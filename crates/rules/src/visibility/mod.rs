//! 가시성 규칙 (SRV-76, D-191): 파티원은 정확히, 비파티 플레이어는 내 지각 반경 안일 때만 굵게, 그 밖은 보이지 않는다.
//! 순수 함수라 I/O 가 없다. 능력치·장비·가방·골드는 등급과 상관없이 본인 외에는 누구에게도 보이지 않는다
//! (그 값을 담는 타입이 다른 플레이어용 응답에 없다: `protocol::snapshot::players`).

use living_world_domain::EntityId;
use living_world_domain::party::PartyBook;
use living_world_domain::visibility::Visibility;

/// `viewer` 가 `other` 를 보는 등급. `distance_km` 는 둘 사이 직선 거리, `radius_km` 는 `viewer` 의 유효 지각 반경이다.
/// 같은 파티는 거리와 접속 여부와 상관없이 `Exact`, 자기 자신은 `Hidden`(목록에 두 번 나오지 않는다).
pub fn grade(
    book: &PartyBook,
    viewer: EntityId,
    other: EntityId,
    distance_km: f64,
    radius_km: f64,
) -> Visibility {
    if viewer == other {
        return Visibility::Hidden;
    }
    if book
        .party_of(viewer)
        .is_some_and(|party| party.is_member(other))
    {
        Visibility::Exact
    } else if distance_km <= radius_km {
        Visibility::Coarse
    } else {
        Visibility::Hidden
    }
}

#[cfg(test)]
mod tests;
