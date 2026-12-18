//! 파티 규칙이 돌려주는 변화. 엔진이 이것을 `party_updated`·`party_invite_received` 같은 이벤트로 바꾼다 (#515).

use living_world_domain::EntityId;
use living_world_domain::party::{InviteId, MoveId, PartyId};

/// 파티를 떠난 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaveReason {
    /// 스스로 나갔다.
    Left,
    /// 파티장이 내보냈다.
    Kicked,
    /// 30분 넘게 끊겨 자동 탈퇴했다 (D-186).
    AutoLeft,
}

/// 파티장이 바뀐 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaderReason {
    /// 파티장이 직접 넘겼다.
    Transferred,
    /// 파티장이 120초 끊겨 자동 위임됐다.
    AutoDelegated,
    /// 파티장이 파티를 떠나 다음 멤버가 이었다.
    Succeeded,
}

/// 해산 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisbandReason {
    /// 파티장이 해산했다.
    ByLeader,
    /// 멤버가 한 명만 남아 파티가 아니게 됐다.
    TooFew,
}

/// 규칙 하나가 만든 변화 (일어난 순서).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyChange {
    Created {
        party: PartyId,
        leader: EntityId,
    },
    InviteSent {
        invite: InviteId,
        party: PartyId,
        to: EntityId,
        expires_at_ms: u64,
    },
    InviteExpired {
        invite: InviteId,
        to: EntityId,
    },
    InviteDeclined {
        invite: InviteId,
        by: EntityId,
    },
    /// 파티에 닿지 못하게 된 초대 (파티 해산·수락한 사람의 다른 초대).
    InviteCancelled {
        invite: InviteId,
        to: EntityId,
    },
    Joined {
        party: PartyId,
        member: EntityId,
    },
    Left {
        party: PartyId,
        member: EntityId,
        reason: LeaveReason,
    },
    LeaderChanged {
        party: PartyId,
        from: EntityId,
        to: EntityId,
        reason: LeaderReason,
    },
    /// 접속 상태가 바뀌었다 (오프라인 표시).
    PresenceChanged {
        party: PartyId,
        member: EntityId,
        online: bool,
    },
    Disbanded {
        party: PartyId,
        reason: DisbandReason,
    },
    /// 파티장이 공동 이동을 제안했다 (준비 확인 시작).
    MoveProposed {
        party: PartyId,
        proposal: MoveId,
    },
    /// 멤버가 준비 여부를 답했다.
    MoveAnswered {
        party: PartyId,
        proposal: MoveId,
        member: EntityId,
        ready: bool,
    },
    /// 준비 확인이 출발 없이 끝났다 (제안자가 나갔거나 갈 사람이 없다).
    MoveCancelled {
        party: PartyId,
        proposal: MoveId,
    },
}
