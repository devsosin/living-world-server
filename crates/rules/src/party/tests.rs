use living_world_domain::EntityId;
use living_world_domain::party::{InviteId, PartyBook, PartyId, Presence};

use super::*;

const A: EntityId = EntityId(1);
const B: EntityId = EntityId(2);
const C: EntityId = EntityId(3);
const D: EntityId = EntityId(4);
const E: EntityId = EntityId(5);

/// A 가 파티를 만들고 `joined` 를 차례로 초대해 모두 수락시킨 파티 (시각 0 에서).
fn party_of(joined: &[EntityId]) -> PartyBook {
    let mut book = PartyBook::default();
    create(&mut book, A).unwrap();
    for &who in joined {
        invite(&mut book, A, who, 0).unwrap();
        let id = InviteId(book.last_invite);
        accept(&mut book, who, id, 1).unwrap();
    }
    book
}

fn members(book: &PartyBook) -> Vec<EntityId> {
    book.parties[0]
        .members
        .iter()
        .map(|m| m.character)
        .collect()
}

#[test]
fn a_party_runs_from_create_to_disband() {
    let mut book = PartyBook::default();
    assert_eq!(
        create(&mut book, A).unwrap(),
        vec![PartyChange::Created {
            party: PartyId(1),
            leader: A
        }]
    );
    let sent = invite(&mut book, A, B, 1_000).unwrap();
    assert_eq!(
        sent,
        vec![PartyChange::InviteSent {
            invite: InviteId(1),
            party: PartyId(1),
            to: B,
            expires_at_ms: 1_000 + INVITE_TTL_MS
        }]
    );
    assert_eq!(
        accept(&mut book, B, InviteId(1), 2_000).unwrap(),
        vec![PartyChange::Joined {
            party: PartyId(1),
            member: B
        }]
    );
    assert!(book.invites.is_empty());
    assert_eq!(members(&book), vec![A, B]);
    let ended = disband(&mut book, A).unwrap();
    assert_eq!(
        ended,
        vec![PartyChange::Disbanded {
            party: PartyId(1),
            reason: DisbandReason::ByLeader
        }]
    );
    assert!(book.parties.is_empty() && book.party_of(B).is_none());
}

#[test]
fn an_invite_expires_after_sixty_seconds() {
    let mut book = PartyBook::default();
    create(&mut book, A).unwrap();
    invite(&mut book, A, B, 10_000).unwrap();
    // 59.999 초: 아직 유효, 60 초: 만료.
    let mut early = book.clone();
    assert!(accept(&mut early, B, InviteId(1), 10_000 + INVITE_TTL_MS - 1).is_ok());
    assert_eq!(
        accept(&mut book, B, InviteId(1), 10_000 + INVITE_TTL_MS),
        Err(PartyError::InviteExpired)
    );
    assert_eq!(
        decline(&mut book, B, InviteId(1), 10_000 + INVITE_TTL_MS),
        Err(PartyError::InviteExpired)
    );
    let swept = tick(&mut book, 10_000 + INVITE_TTL_MS);
    assert_eq!(
        swept,
        vec![PartyChange::InviteExpired {
            invite: InviteId(1),
            to: B
        }]
    );
    assert!(book.invites.is_empty());
    assert!(tick(&mut book, 10_000 + INVITE_TTL_MS).is_empty());
}

#[test]
fn capacity_counts_members_and_live_invites_and_expired_ones_free_a_seat() {
    let mut book = party_of(&[B]);
    invite(&mut book, A, C, 100).unwrap();
    invite(&mut book, A, D, 100).unwrap();
    // 멤버 2 + 유효한 초대 2 = 정원 4: 더 보낼 수 없다.
    assert_eq!(invite(&mut book, A, E, 100), Err(PartyError::PartyFull));
    // 초대가 만료되면 자리가 난다.
    assert!(invite(&mut book, A, E, 100 + INVITE_TTL_MS).is_ok());
    // 정원 4 가 다 차면 어떤 초대도 불가.
    let mut full = party_of(&[B, C, D]);
    assert_eq!(full.parties[0].members.len(), CAPACITY);
    assert_eq!(invite(&mut full, A, E, 5), Err(PartyError::PartyFull));
}

#[test]
fn invite_checks_leader_target_and_duplicates() {
    let mut book = party_of(&[B]);
    assert_eq!(invite(&mut book, B, C, 0), Err(PartyError::NotPartyLeader));
    assert_eq!(invite(&mut book, C, D, 0), Err(PartyError::NotInParty));
    assert_eq!(invite(&mut book, A, A, 0), Err(PartyError::SelfTarget));
    assert_eq!(invite(&mut book, A, B, 0), Err(PartyError::AlreadyInParty));
    invite(&mut book, A, C, 0).unwrap();
    assert_eq!(invite(&mut book, A, C, 1), Err(PartyError::AlreadyInvited));
    // 만료된 뒤에는 다시 초대할 수 있다.
    assert!(invite(&mut book, A, C, INVITE_TTL_MS).is_ok());
}

#[test]
fn one_person_one_party_and_invites_belong_to_their_target() {
    let mut book = party_of(&[B]);
    assert_eq!(create(&mut book, B), Err(PartyError::AlreadyInParty));
    // 다른 사람의 초대 번호로는 수락도 거절도 못 한다 (남의 초대는 없는 것과 같다).
    invite(&mut book, A, C, 0).unwrap();
    let id = InviteId(book.last_invite);
    assert_eq!(accept(&mut book, D, id, 1), Err(PartyError::InviteNotFound));
    assert_eq!(
        decline(&mut book, D, id, 1),
        Err(PartyError::InviteNotFound)
    );
    assert_eq!(
        accept(&mut book, C, InviteId(99), 1),
        Err(PartyError::InviteNotFound)
    );
    // 거절하면 초대가 사라진다.
    decline(&mut book, C, id, 1).unwrap();
    assert!(book.invites.is_empty());
}

#[test]
fn accepting_one_invite_cancels_the_others_to_the_same_person() {
    let mut book = PartyBook::default();
    create(&mut book, A).unwrap();
    create(&mut book, B).unwrap();
    invite(&mut book, A, C, 0).unwrap();
    invite(&mut book, B, C, 0).unwrap();
    let changes = accept(&mut book, C, InviteId(1), 1).unwrap();
    assert_eq!(
        changes,
        vec![
            PartyChange::Joined {
                party: PartyId(1),
                member: C
            },
            PartyChange::InviteCancelled {
                invite: InviteId(2),
                to: C
            }
        ]
    );
    assert!(book.invites.is_empty());
}

#[test]
fn rejected_commands_leave_the_book_unchanged() {
    let mut book = party_of(&[B]);
    invite(&mut book, A, C, 0).unwrap();
    let before = book.clone();
    assert!(invite(&mut book, B, D, 0).is_err());
    assert!(kick(&mut book, B, A).is_err());
    assert!(transfer(&mut book, A, A).is_err());
    assert!(transfer(&mut book, A, D).is_err());
    assert!(kick(&mut book, A, D).is_err());
    assert!(disband(&mut book, B).is_err());
    assert!(leave(&mut book, D).is_err());
    assert!(accept(&mut book, C, InviteId(2), INVITE_TTL_MS).is_err());
    assert_eq!(book, before);
}

#[test]
fn the_leader_can_transfer_kick_and_the_rest_cannot() {
    let mut book = party_of(&[B, C]);
    assert_eq!(transfer(&mut book, B, C), Err(PartyError::NotPartyLeader));
    assert_eq!(
        transfer(&mut book, A, B).unwrap(),
        vec![PartyChange::LeaderChanged {
            party: PartyId(1),
            from: A,
            to: B,
            reason: LeaderReason::Transferred
        }]
    );
    assert_eq!(kick(&mut book, A, C), Err(PartyError::NotPartyLeader));
    assert_eq!(
        kick(&mut book, B, C).unwrap(),
        vec![PartyChange::Left {
            party: PartyId(1),
            member: C,
            reason: LeaveReason::Kicked
        }]
    );
    assert_eq!(members(&book), vec![A, B]);
}

#[test]
fn a_party_of_one_is_not_a_party_so_the_last_leave_disbands_and_cancels_invites() {
    let mut book = party_of(&[B]);
    invite(&mut book, A, C, 5).unwrap();
    let changes = leave(&mut book, B).unwrap();
    assert_eq!(
        changes,
        vec![
            PartyChange::Left {
                party: PartyId(1),
                member: B,
                reason: LeaveReason::Left
            },
            PartyChange::InviteCancelled {
                invite: InviteId(2),
                to: C
            },
            PartyChange::Disbanded {
                party: PartyId(1),
                reason: DisbandReason::TooFew
            }
        ]
    );
    assert!(book.parties.is_empty() && book.invites.is_empty());
    // 만들기만 하고 혼자 나가도 같다.
    let mut solo = PartyBook::default();
    create(&mut solo, A).unwrap();
    leave(&mut solo, A).unwrap();
    assert!(solo.parties.is_empty());
}

#[test]
fn when_the_leader_leaves_the_next_online_member_in_join_order_leads() {
    let mut book = party_of(&[B, C, D]);
    set_offline(&mut book, B, 10);
    let changes = leave(&mut book, A).unwrap();
    assert_eq!(
        changes[1],
        PartyChange::LeaderChanged {
            party: PartyId(1),
            from: A,
            to: C,
            reason: LeaderReason::Succeeded
        }
    );
    assert_eq!(book.parties[0].leader, C);
    // 모두 끊겼다면 가입 순서 첫 멤버가 잇는다.
    let mut dark = party_of(&[B, C]);
    set_offline(&mut dark, B, 10);
    set_offline(&mut dark, C, 10);
    leave(&mut dark, A).unwrap();
    assert_eq!(dark.parties[0].leader, B);
}

#[test]
fn the_leader_is_replaced_after_one_hundred_twenty_seconds_offline() {
    let mut book = party_of(&[B, C]);
    // 가입 순서의 다음이 끊겨 있으면 건너뛴다.
    set_offline(&mut book, B, 5_000);
    set_offline(&mut book, A, 1_000);
    assert!(tick(&mut book, 1_000 + LEADER_GRACE_MS - 1).is_empty());
    let changes = tick(&mut book, 1_000 + LEADER_GRACE_MS);
    assert_eq!(
        changes,
        vec![PartyChange::LeaderChanged {
            party: PartyId(1),
            from: A,
            to: C,
            reason: LeaderReason::AutoDelegated
        }]
    );
    // A 는 파티에 남은 채 오프라인 멤버이고, 돌아와도 파티장이 되돌아가지 않는다.
    assert!(book.parties[0].is_member(A));
    set_online(&mut book, A);
    assert!(tick(&mut book, 1_000 + 2 * LEADER_GRACE_MS).is_empty());
    assert_eq!(book.parties[0].leader, C);
}

#[test]
fn a_leader_who_returns_in_time_keeps_the_party_and_nobody_online_means_no_delegation() {
    let mut book = party_of(&[B]);
    set_offline(&mut book, A, 0);
    set_online(&mut book, A);
    assert!(tick(&mut book, 10 * LEADER_GRACE_MS).is_empty());
    assert_eq!(book.parties[0].leader, A);
    // 다 끊겼으면 넘길 사람이 없다 (30분 전까지는 그대로).
    set_offline(&mut book, A, 0);
    set_offline(&mut book, B, 0);
    assert!(tick(&mut book, AUTO_LEAVE_MS - 1).is_empty());
    assert_eq!(book.parties[0].leader, A);
}

#[test]
fn presence_marks_offline_members_and_keeps_the_first_disconnect_time() {
    let mut book = party_of(&[B]);
    assert_eq!(
        set_offline(&mut book, B, 100),
        vec![PartyChange::PresenceChanged {
            party: PartyId(1),
            member: B,
            online: false
        }]
    );
    assert!(set_offline(&mut book, B, 900).is_empty());
    assert_eq!(
        book.parties[0].member(B).unwrap().presence,
        Presence::Offline { since_ms: 100 }
    );
    assert_eq!(book.parties[0].online().count(), 1);
    assert_eq!(set_online(&mut book, B).len(), 1);
    assert!(set_online(&mut book, B).is_empty());
    assert!(set_online(&mut book, E).is_empty());
}

#[test]
fn a_member_offline_for_thirty_minutes_leaves_automatically() {
    let mut book = party_of(&[B, C]);
    set_offline(&mut book, C, 1_000);
    assert!(tick(&mut book, 1_000 + AUTO_LEAVE_MS - 1).is_empty());
    let changes = tick(&mut book, 1_000 + AUTO_LEAVE_MS);
    assert_eq!(
        changes,
        vec![PartyChange::Left {
            party: PartyId(1),
            member: C,
            reason: LeaveReason::AutoLeft
        }]
    );
    assert_eq!(members(&book), vec![A, B]);
    // 한 명만 남게 되면 파티가 없어진다.
    set_offline(&mut book, B, 2_000_000);
    let changes = tick(&mut book, 2_000_000 + AUTO_LEAVE_MS);
    assert!(matches!(
        changes.last(),
        Some(PartyChange::Disbanded {
            reason: DisbandReason::TooFew,
            ..
        })
    ));
    assert!(book.parties.is_empty());
}

#[test]
fn an_offline_leader_gone_thirty_minutes_hands_over_through_the_same_path() {
    let mut book = party_of(&[B, C]);
    set_offline(&mut book, A, 0);
    set_offline(&mut book, B, 0);
    // 한 번에 오래 지난 tick: A·B 가 탈퇴하면 C 혼자라 파티가 없어진다.
    let changes = tick(&mut book, AUTO_LEAVE_MS);
    assert!(book.parties.is_empty());
    assert_eq!(
        changes
            .iter()
            .filter(|c| matches!(c, PartyChange::Left { .. }))
            .count(),
        2
    );
    // 파티장만 오래 끊기고 셋이 남는 경우: 파티장 자리는 접속 중인 멤버에게 간다.
    let mut four = party_of(&[B, C, D]);
    set_offline(&mut four, A, 0);
    tick(&mut four, AUTO_LEAVE_MS);
    assert_eq!(members(&four), vec![B, C, D]);
    assert_eq!(four.parties[0].leader, B);
}

#[test]
fn ids_keep_counting_so_a_new_party_never_reuses_an_old_number() {
    let mut book = PartyBook::default();
    create(&mut book, A).unwrap();
    disband(&mut book, A).unwrap();
    let again = create(&mut book, A).unwrap();
    assert_eq!(
        again,
        vec![PartyChange::Created {
            party: PartyId(2),
            leader: A
        }]
    );
}

mod ready_check {
    use living_world_domain::map::MapPoint;
    use living_world_domain::party::MoveId;

    use super::*;

    const TARGET: MapPoint = MapPoint { x: 3.0, y: 4.0 };

    fn draft(eligible: &[EntityId]) -> Draft {
        Draft {
            target: TARGET,
            run: false,
            eligible: eligible.to_vec(),
            speed_kmh: 4.0,
            slowest: eligible[0],
        }
    }

    /// A 파티장, B·C 멤버: A 가 B·C 에게 제안한 직후 (시각 1_000).
    fn proposed() -> PartyBook {
        let mut book = party_of(&[B, C]);
        propose(&mut book, A, draft(&[A, B, C]), 1_000).unwrap();
        book
    }

    #[test]
    fn the_proposer_is_ready_and_the_check_ends_in_thirty_seconds() {
        let mut book = party_of(&[B]);
        let outcome = propose(&mut book, A, draft(&[A, B]), 1_000).unwrap();
        assert_eq!(
            outcome.changes,
            vec![PartyChange::MoveProposed {
                party: PartyId(1),
                proposal: MoveId(1)
            }]
        );
        let found = book.move_of(PartyId(1)).unwrap();
        assert_eq!(found.ready, vec![A]);
        assert_eq!(found.deadline_ms, 1_000 + READY_CHECK_MS);
    }

    #[test]
    fn only_the_leader_proposes_and_only_one_check_runs_at_a_time() {
        let mut book = party_of(&[B]);
        assert_eq!(
            propose(&mut book, B, draft(&[A, B]), 0).unwrap_err(),
            PartyError::NotPartyLeader
        );
        assert_eq!(
            propose(&mut book, D, draft(&[A, B]), 0).unwrap_err(),
            PartyError::NotInParty
        );
        assert_eq!(
            propose(&mut book, A, draft(&[A]), 0).unwrap_err(),
            PartyError::NoOneToGo
        );
        assert!(book.moves.is_empty());
        propose(&mut book, A, draft(&[A, B]), 0).unwrap();
        assert_eq!(
            propose(&mut book, A, draft(&[A, B]), 0).unwrap_err(),
            PartyError::MoveInProgress
        );
        assert_eq!(
            open_party(&book, A).unwrap_err(),
            PartyError::MoveInProgress
        );
    }

    #[test]
    fn everyone_ready_departs_at_once() {
        let mut book = proposed();
        let first = answer(&mut book, B, MoveId(1), true, 2_000).unwrap();
        assert!(first.departure.is_none());
        let last = answer(&mut book, C, MoveId(1), true, 3_000).unwrap();
        let departure = last.departure.expect("전원이 준비했다");
        assert_eq!(departure.travellers, vec![A, B, C]);
        assert!(departure.stayed.is_empty());
        assert!(book.moves.is_empty());
    }

    #[test]
    fn an_answer_can_change_until_the_deadline() {
        let mut book = proposed();
        answer(&mut book, B, MoveId(1), true, 2_000).unwrap();
        answer(&mut book, B, MoveId(1), false, 3_000).unwrap();
        assert_eq!(book.move_of(PartyId(1)).unwrap().ready, vec![A]);
        // 마감 시각부터는 답할 수 없다 (틱이 마감한다).
        let late = 1_000 + READY_CHECK_MS;
        assert_eq!(
            answer(&mut book, B, MoveId(1), true, late).unwrap_err(),
            PartyError::MoveNotFound
        );
        assert_eq!(
            answer(&mut book, B, MoveId(9), true, 2_000).unwrap_err(),
            PartyError::MoveNotFound
        );
    }

    #[test]
    fn at_the_deadline_only_the_ready_depart_and_the_rest_stay_in_the_party() {
        let mut book = proposed();
        answer(&mut book, B, MoveId(1), true, 2_000).unwrap();
        assert!(settle(&mut book, 1_000 + READY_CHECK_MS - 1).is_empty());
        let outcomes = settle(&mut book, 1_000 + READY_CHECK_MS);
        let departure = outcomes[0].departure.clone().expect("준비한 멤버가 있다");
        assert_eq!(departure.travellers, vec![A, B]);
        assert_eq!(departure.stayed, vec![C]);
        assert_eq!(members(&book), vec![A, B, C]);
        assert!(book.moves.is_empty());
    }

    #[test]
    fn an_offline_member_does_not_hold_the_party_and_does_not_travel() {
        let mut book = proposed();
        set_offline(&mut book, C, 1_500);
        let outcome = answer(&mut book, B, MoveId(1), true, 2_000).unwrap();
        let departure = outcome.departure.expect("접속 중인 멤버는 모두 준비했다");
        assert_eq!(departure.travellers, vec![A, B]);
        assert_eq!(departure.stayed, vec![C]);
    }

    #[test]
    fn only_members_who_were_eligible_can_answer() {
        let mut book = party_of(&[B, C]);
        propose(&mut book, A, draft(&[A, B]), 0).unwrap();
        assert_eq!(
            answer(&mut book, C, MoveId(1), true, 1).unwrap_err(),
            PartyError::NotEligible
        );
        assert_eq!(
            answer(&mut book, D, MoveId(1), true, 1).unwrap_err(),
            PartyError::NotInParty
        );
    }

    #[test]
    fn a_check_with_nobody_left_to_go_is_cancelled() {
        let mut book = proposed();
        answer(&mut book, B, MoveId(1), true, 2_000).unwrap();
        // 제안자가 나가면 확인이 거둬진다.
        let changes = leave(&mut book, A).unwrap();
        assert!(changes.contains(&PartyChange::MoveCancelled {
            party: PartyId(1),
            proposal: MoveId(1)
        }));
        assert!(book.moves.is_empty());
    }

    #[test]
    fn a_member_who_leaves_is_dropped_from_the_check_and_a_disband_ends_it() {
        let mut book = proposed();
        leave(&mut book, C).unwrap();
        let found = book.move_of(PartyId(1)).unwrap();
        assert_eq!(found.eligible, vec![A, B]);
        disband(&mut book, A).unwrap();
        assert!(book.moves.is_empty());
    }

    #[test]
    fn a_deadline_with_nobody_travelling_cancels() {
        let mut book = proposed();
        set_offline(&mut book, A, 1_500);
        let outcomes = settle(&mut book, 1_000 + READY_CHECK_MS);
        assert_eq!(outcomes.len(), 1);
        assert!(outcomes[0].departure.is_none());
        assert_eq!(
            outcomes[0].changes,
            vec![PartyChange::MoveCancelled {
                party: PartyId(1),
                proposal: MoveId(1)
            }]
        );
    }
}
