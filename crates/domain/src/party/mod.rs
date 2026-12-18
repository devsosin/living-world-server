//! 파티 상태 (SRV-74, design/12 "파티", D-186): 2~4인이 함께 움직이는 단위와 보낸 초대의 장부.
//! 시각은 모두 **실시간 밀리초**다 (게임 시계가 아니다: 초대 만료·접속 끊김은 사람의 시간으로 센다).
//! 데이터와 조회만 있고 상태를 바꾸는 규칙은 `rules::party` 에 있다. 순수 데이터라 I/O 가 없다.

use serde::{Deserialize, Serialize};

use crate::EntityId;
use crate::map::MapPoint;

/// 파티 식별자.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PartyId(pub u64);

/// 초대 식별자.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct InviteId(pub u64);

/// 공동 이동 제안 식별자 (D-187). 파티 안에서 겹치지 않는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MoveId(pub u64);

/// 멤버의 접속 상태. 끊긴 멤버는 파티에 남지만 "오프라인" 으로 보이고 파티 이동·전투에서 빠진다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Presence {
    Online,
    /// `since_ms` 부터 끊겨 있다 (끊긴 시각이고 마지막으로 다시 끊긴 시각이 아니다).
    Offline {
        since_ms: u64,
    },
}

/// 파티 멤버 한 명.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub character: EntityId,
    pub presence: Presence,
}

/// 파티. `members` 는 **가입 순서**이고 파티장도 그 안에 있다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Party {
    pub id: PartyId,
    pub leader: EntityId,
    pub members: Vec<Member>,
}

impl Party {
    pub fn member(&self, character: EntityId) -> Option<&Member> {
        self.members.iter().find(|m| m.character == character)
    }

    pub fn is_member(&self, character: EntityId) -> bool {
        self.member(character).is_some()
    }

    pub fn is_leader(&self, character: EntityId) -> bool {
        self.leader == character
    }

    /// 접속 중인 멤버 (가입 순서). 파티 이동·전투에 들어갈 수 있는 사람이다.
    pub fn online(&self) -> impl Iterator<Item = &Member> {
        self.members
            .iter()
            .filter(|m| m.presence == Presence::Online)
    }
}

/// 보낸 초대: 파티장이 `to` 에게 보내고 `expires_at_ms` 가 되면 사라진다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    pub id: InviteId,
    pub party: PartyId,
    pub from: EntityId,
    pub to: EntityId,
    pub expires_at_ms: u64,
}

/// 진행 중인 공동 이동 준비 확인 (D-187): 파티장이 목적지를 제안하고 멤버가 실시간 30초 안에 준비한다.
/// 파티마다 하나. 전원이 준비하거나 `deadline_ms` 가 되면 `rules::party` 가 거두고 출발 명단을 돌려준다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoveProposal {
    pub id: MoveId,
    pub party: PartyId,
    pub proposed_by: EntityId,
    pub target: MapPoint,
    /// 달리기로 가자는 제안인가 (아니면 걷기).
    pub run: bool,
    /// 준비를 답할 수 있는 멤버 (제안 때 접속 중이고 파티장과 같은 자리의 쉬는 사람, 가입 순서).
    pub eligible: Vec<EntityId>,
    /// 지금 준비한 멤버 (제안자는 제안과 함께 준비한다).
    pub ready: Vec<EntityId>,
    /// 준비 확인이 끝나는 실시간(Unix ms).
    pub deadline_ms: u64,
    /// 제안 때 계산한 파티 속도 (km/h, 가장 느린 멤버 기준)와 그 멤버: 보여 주기용이고 출발 때 다시 계산한다.
    pub speed_kmh: f64,
    pub slowest: EntityId,
}

/// 월드의 모든 파티와 초대, 번호 발급 상태.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PartyBook {
    pub parties: Vec<Party>,
    pub invites: Vec<Invite>,
    /// 진행 중인 공동 이동 준비 확인 (파티마다 하나).
    #[serde(default)]
    pub moves: Vec<MoveProposal>,
    /// 마지막으로 발급한 파티·초대·이동 제안 번호 (재시작해도 번호가 겹치지 않는다).
    pub last_party: u64,
    pub last_invite: u64,
    #[serde(default)]
    pub last_move: u64,
}

impl PartyBook {
    /// 캐릭터가 속한 파티 (한 사람은 한 파티에만).
    pub fn party_of(&self, character: EntityId) -> Option<&Party> {
        self.parties.iter().find(|p| p.is_member(character))
    }

    pub fn party(&self, id: PartyId) -> Option<&Party> {
        self.parties.iter().find(|p| p.id == id)
    }

    /// 파티의 진행 중인 준비 확인.
    pub fn move_of(&self, party: PartyId) -> Option<&MoveProposal> {
        self.moves.iter().find(|m| m.party == party)
    }

    pub fn invite(&self, id: InviteId) -> Option<&Invite> {
        self.invites.iter().find(|i| i.id == id)
    }

    /// `now_ms` 에 아직 유효한 초대 (만료 시각이 되면 유효하지 않다).
    pub fn live_invites(&self, now_ms: u64) -> impl Iterator<Item = &Invite> + Clone {
        self.invites
            .iter()
            .filter(move |i| i.expires_at_ms > now_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_roundtrips_through_json_for_persistence() {
        let book = PartyBook {
            parties: vec![Party {
                id: PartyId(1),
                leader: EntityId(7),
                members: vec![
                    Member {
                        character: EntityId(7),
                        presence: Presence::Online,
                    },
                    Member {
                        character: EntityId(8),
                        presence: Presence::Offline { since_ms: 5 },
                    },
                ],
            }],
            invites: vec![],
            moves: vec![MoveProposal {
                id: MoveId(1),
                party: PartyId(1),
                proposed_by: EntityId(7),
                target: MapPoint { x: 1.0, y: 2.0 },
                run: false,
                eligible: vec![EntityId(7)],
                ready: vec![EntityId(7)],
                deadline_ms: 30_000,
                speed_kmh: 4.0,
                slowest: EntityId(7),
            }],
            last_party: 1,
            last_invite: 0,
            last_move: 1,
        };
        let json = serde_json::to_string(&book).unwrap();
        assert_eq!(serde_json::from_str::<PartyBook>(&json).unwrap(), book);
    }
}
