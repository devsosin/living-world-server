//! 다른 플레이어 보기 (SRV-76, D-191): 수신자마다 서버에서 거른 목록. 클라이언트가 가려 주는 방식이 아니다.
//!
//! - **파티원**: 위치·HP/MP·접속 여부를 정확히.
//! - **비파티 플레이어**: 내 지각 반경 안일 때만 이름·방위·거리(굵게)·직업명.
//! - 능력치·장비·가방·골드는 이 응답에 담을 자리가 없다 (본인의 `character` 에만 있다).
//!
//! `visible_players` 는 순수 함수다: 수신자별 스냅샷 조립(#512)이 월드 상태에서 `PlayerFacts` 를 모아
//! 이 함수를 불러 `Snapshot::players` 에 넣는다. 이벤트 배포 범위도 같은 등급(`rules::visibility::grade`)을 쓴다.

use std::cmp::Ordering;

use living_world_domain::EntityId;
use living_world_domain::map::{Bearing, MapPoint};
use living_world_domain::party::PartyBook;
use living_world_domain::roamer::{RoamerKind, Tier};
use living_world_domain::visibility::Visibility;
use living_world_rules::perception::{roamer_tier, round_for};
use living_world_rules::visibility::grade;
use serde::{Deserialize, Serialize};

/// 월드가 아는 플레이어 한 명의 사실 (서버 안에서만 쓴다, 직렬화하지 않는다).
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerFacts {
    pub id: EntityId,
    pub name: String,
    /// 직업 이름 (표시용).
    pub job: String,
    pub point: MapPoint,
    pub hp: u32,
    pub max_hp: u32,
    pub mp: u32,
    pub max_mp: u32,
    pub online: bool,
}

/// 보는 사람: 누구이고 어디에서 얼마나 멀리 지각하는가 (`NearbyView.radius_km` 와 같은 유효 반경).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewer {
    pub id: EntityId,
    pub point: MapPoint,
    pub radius_km: f64,
}

/// 파티원: 정확한 정보 (위치·HP·MP). 파티 구성(`PartyMemberView`)과 다른 것이다: 이쪽은 `players` 목록의 한 항목이라 시야 규칙으로 걸러진다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartyPlayerView {
    pub id: EntityId,
    pub name: String,
    pub job: String,
    pub point: MapPoint,
    pub hp: u32,
    pub max_hp: u32,
    pub mp: u32,
    pub max_mp: u32,
    /// 끊긴 멤버는 파티에 남지만 "오프라인" 으로 보인다.
    pub online: bool,
}

/// 지각 반경 안의 비파티 플레이어: 거친 정보 (정확한 좌표·HP 는 없다).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NearbyPlayerView {
    pub name: String,
    pub job: String,
    pub bearing: Bearing,
    /// 가까움은 0.5 km 단위, 그 밖은 1 km 단위로 반올림한 거리 (주변 목록과 같다).
    pub distance_km: f64,
}

/// 스냅샷 `players` 의 항목. 모르는 `visibility` 값은 클라이언트가 무시한다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "visibility", rename_all = "snake_case")]
pub enum PlayerView {
    Party(PartyPlayerView),
    Nearby(NearbyPlayerView),
}

/// `viewer` 에게 보이는 다른 플레이어 (정렬: 파티원은 ID 순, 그다음 가까운 순·이름 순).
/// `others` 에 `viewer` 자신이 있어도 빠진다. 보이지 않는 사람의 값은 복사하지 않는다.
pub fn visible_players(
    viewer: Viewer,
    book: &PartyBook,
    others: &[PlayerFacts],
) -> Vec<PlayerView> {
    let mut seen: Vec<(f64, PlayerView)> = others
        .iter()
        .filter_map(|other| {
            let distance = viewer.point.distance(other.point);
            match grade(book, viewer.id, other.id, distance, viewer.radius_km) {
                Visibility::Exact => Some((distance, PlayerView::Party(party_view(other)))),
                Visibility::Coarse => Some((distance, nearby_view(viewer, other, distance))),
                Visibility::Hidden => None,
            }
        })
        .collect();
    seen.sort_by(|(a_distance, a), (b_distance, b)| match (a, b) {
        (PlayerView::Party(a), PlayerView::Party(b)) => a.id.0.cmp(&b.id.0),
        (PlayerView::Party(_), PlayerView::Nearby(_)) => Ordering::Less,
        (PlayerView::Nearby(_), PlayerView::Party(_)) => Ordering::Greater,
        (PlayerView::Nearby(a), PlayerView::Nearby(b)) => a_distance
            .total_cmp(b_distance)
            .then_with(|| a.name.cmp(&b.name)),
    });
    seen.into_iter().map(|(_, view)| view).collect()
}

fn party_view(other: &PlayerFacts) -> PartyPlayerView {
    PartyPlayerView {
        id: other.id,
        name: other.name.clone(),
        job: other.job.clone(),
        point: other.point,
        hp: other.hp,
        max_hp: other.max_hp,
        mp: other.mp,
        max_mp: other.max_mp,
        online: other.online,
    }
}

fn nearby_view(viewer: Viewer, other: &PlayerFacts, distance: f64) -> PlayerView {
    // 반경 안이라 가까움(`R/3`)·먼 곳 둘 중 하나다 (주변 목록의 거리 반올림과 같은 규칙).
    let tier = roamer_tier(RoamerKind::Traveller, distance, viewer.radius_km).unwrap_or(Tier::Far);
    PlayerView::Nearby(NearbyPlayerView {
        name: other.name.clone(),
        job: other.job.clone(),
        bearing: Bearing::between(viewer.point, other.point),
        distance_km: round_for(tier, distance),
    })
}

#[cfg(test)]
mod tests;
