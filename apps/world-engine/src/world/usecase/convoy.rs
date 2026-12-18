//! 파티 공동 이동의 짝 찾기 (D-187): 같은 파티에서 같은 경로·시간표로 가고 있는 멤버들. 따로 저장하는 장부가 없다:
//! 멤버마다 자기 `Travel` 이 있고, 같은 시간표(`Travel::same_course`)를 쓰면 짝이다. 그래서 재시작해도 짝이 그대로이고,
//! 누가 혼자 방향을 바꾸거나 멈추면 저절로 짝에서 빠진다. 조우 판정·도착 판정은 짝 중 첫 멤버(가입 순서)만 굴린다.

use living_world_domain::EntityId;

use crate::world::types::WorldState;

/// `id` 와 함께 가는 멤버들 (가입 순서, `id` 포함). 혼자 가거나 이동 중이 아니거나 파티가 없으면 `id` 하나뿐이다.
pub(super) fn of(state: &WorldState, id: u64) -> Vec<u64> {
    let course = state.personal_of(id).and_then(|me| me.travel.as_ref());
    let party = state.parties.party_of(EntityId(id));
    let (Some(course), Some(party)) = (course, party) else {
        return vec![id];
    };
    party
        .members
        .iter()
        .map(|member| member.character.0)
        .filter(|&member| {
            member == id
                || state
                    .personal_of(member)
                    .and_then(|other| other.travel.as_ref())
                    .is_some_and(|travel| travel.same_course(course))
        })
        .collect()
}
