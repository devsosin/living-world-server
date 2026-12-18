//! 파티 명령·알림·시간 처리·영속 (#515). 규칙 자체(정원·만료·위임)는 `rules::party` 가 시험한다: 여기서는 연결만 본다.

mod travel;

use std::sync::Arc;

use living_world_domain::EntityId;
use living_world_domain::ids::AccountId;
use living_world_domain::party::Presence;
use living_world_domain::time::GameTime;
use living_world_protocol::{
    ActionId, ActionRequest, ErrorCode, EventBody, EventSeq, IdempotencyKey, InviteEnd,
    StateVersion,
};
use living_world_rules::party::{INVITE_TTL_MS, LEADER_GRACE_MS, create};

use super::{restored, tick};
use crate::clock::{Clock, ClockReading, ManualTime, ScaledClock};
use crate::world::errors::WorldError;
use crate::world::repository::{WorldStore, builtin_state};
use crate::world::roster::{Caller, Personal, Player, Roster, Seat};
use crate::world::types::WorldState;
use crate::world::usecase::{act, snapshot};

const IDS: [u64; 5] = [1_000_001, 1_000_002, 1_000_003, 1_000_004, 1_000_005];
const NAMES: [&str; 5] = ["가온", "나래", "다솜", "라온", "마루"];

struct Rig {
    store: WorldStore,
    clock: Arc<ScaledClock>,
    time: Arc<ManualTime>,
}

impl Rig {
    async fn snap(&self, who: usize) -> living_world_protocol::Snapshot {
        snapshot(seat(self, who), self.clock.clone(), Default::default())
            .await
            .unwrap()
    }

    /// `who` 가 행동한다 (키는 행동마다 새로 만든다).
    async fn act(
        &self,
        who: usize,
        action: ActionId,
        target: Option<String>,
    ) -> Result<(), WorldError> {
        let version = self.snap(who).await.state_version.0;
        let key = format!("{who}-{action:?}-{target:?}-{version}");
        act(
            seat(self, who),
            self.clock.clone(),
            request(action, target, version, &key),
        )
        .await
        .map(drop)
    }

    async fn events(&self, who: usize) -> Vec<EventBody> {
        seat(self, who)
            .run(|state| {
                state
                    .events
                    .since(EventSeq(0))
                    .into_iter()
                    .map(|event| event.body)
                    .collect()
            })
            .await
            .unwrap()
    }

    /// `who` 가 `to` 를 초대하고 `to` 가 수락한다.
    async fn join(&self, who: usize, to: usize) {
        self.act(who, ActionId::PartyInvite, Some(NAMES[to].into()))
            .await
            .unwrap();
        let invite = self.snap(to).await.party_invites[0].invite_id;
        self.act(to, ActionId::PartyAccept, Some(invite.to_string()))
            .await
            .unwrap();
    }

    async fn now_ms(&self) -> u64 {
        self.clock.now().server_time_ms
    }
}

fn seat(rig: &Rig, index: usize) -> Seat {
    Seat::new(
        &rig.store,
        &Player {
            caller: Caller::Account(account(index)),
            character: None,
        },
    )
}

fn request(action: ActionId, target: Option<String>, version: u64, key: &str) -> ActionRequest {
    ActionRequest {
        action_id: action,
        target_id: target,
        replace_target_id: None,
        target: None,
        mode: None,
        kind: None,
        amount: None,
        continue_after_battle: None,
        ready: None,
        slot: None,
        count: None,
        choice: None,
        filter: None,
        formation: None,
        skills: None,
        choice_id: None,
        expected_state_version: StateVersion(version),
        idempotency_key: IdempotencyKey(key.into()),
    }
}

fn account(index: usize) -> AccountId {
    AccountId::new(format!("acct-{index}"))
}

fn rig(count: usize) -> Rig {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(63_189_600), 6.0));
    Rig {
        store: WorldStore::spawn(world(count)),
        clock,
        time,
    }
}

fn world(count: usize) -> WorldState {
    let mut state = builtin_state().unwrap();
    let first = state.character.id.0;
    state.character.id = EntityId(IDS[0]);
    state.character.name = NAMES[0].into();
    state.roster = Roster::new(IDS[0]);
    state.roster.set_owner(IDS[0], Some(account(0)));
    let _ = first;
    for index in 1..count {
        let mut other = builtin_state().unwrap();
        other.character.id = EntityId(IDS[index]);
        other.character.name = NAMES[index].into();
        assert!(state.admit(Personal::of(other), Some(account(index))));
    }
    state
}

fn code(error: WorldError) -> ErrorCode {
    match error {
        WorldError::Rejected(error) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

#[tokio::test]
async fn an_invite_reaches_the_invitee_and_accepting_updates_both_members() {
    let rig = rig(2);
    rig.act(0, ActionId::PartyInvite, Some(NAMES[1].into()))
        .await
        .unwrap();
    // 받은 초대는 상대의 스냅샷과 이벤트에만 있다.
    let invites = rig.snap(1).await.party_invites;
    assert_eq!(invites.len(), 1);
    assert_eq!(invites[0].from_name, NAMES[0]);
    assert!(rig.snap(0).await.party_invites.is_empty());
    assert!(
        rig.events(1)
            .await
            .iter()
            .any(|body| matches!(body, EventBody::PartyInviteReceived { .. }))
    );
    rig.act(
        1,
        ActionId::PartyAccept,
        Some(invites[0].invite_id.to_string()),
    )
    .await
    .unwrap();
    for who in [0, 1] {
        let snap = rig.snap(who).await;
        let party = snap.party.expect("파티가 있다");
        assert_eq!(party.leader, EntityId(IDS[0]));
        assert_eq!(party.members.len(), 2);
        assert!(snap.party_invites.is_empty());
        assert!(matches!(
            rig.events(who).await.last(),
            Some(EventBody::PartyUpdated { party: Some(_) })
        ));
    }
}

#[tokio::test]
async fn only_the_leader_can_invite_and_a_full_party_refuses() {
    let rig = rig(5);
    rig.join(0, 1).await;
    rig.join(0, 2).await;
    rig.join(0, 3).await;
    let error = rig
        .act(1, ActionId::PartyInvite, Some(NAMES[4].into()))
        .await
        .unwrap_err();
    assert_eq!(code(error), ErrorCode::NotPartyLeader);
    let error = rig
        .act(0, ActionId::PartyInvite, Some(NAMES[4].into()))
        .await
        .unwrap_err();
    assert_eq!(code(error), ErrorCode::PartyFull);
    // 파티에 있는 사람을 다시 초대할 수 없다.
    let error = rig
        .act(0, ActionId::PartyInvite, Some(NAMES[1].into()))
        .await
        .unwrap_err();
    assert_eq!(code(error), ErrorCode::AlreadyInParty);
}

#[tokio::test]
async fn a_duplicate_invite_and_an_unknown_target_are_refused_without_a_stray_party() {
    let rig = rig(2);
    let error = rig
        .act(0, ActionId::PartyInvite, Some("없는사람".into()))
        .await
        .unwrap_err();
    assert_eq!(code(error), ErrorCode::TargetNotFound);
    assert!(rig.snap(0).await.party.is_none());
    rig.act(0, ActionId::PartyInvite, Some(NAMES[1].into()))
        .await
        .unwrap();
    let error = rig
        .act(0, ActionId::PartyInvite, Some(NAMES[1].into()))
        .await
        .unwrap_err();
    assert_eq!(code(error), ErrorCode::InvalidAction);
}

#[tokio::test]
async fn an_invite_expires_after_sixty_real_seconds() {
    let rig = rig(2);
    rig.act(0, ActionId::PartyInvite, Some(NAMES[1].into()))
        .await
        .unwrap();
    let invite = rig.snap(1).await.party_invites[0].invite_id;
    rig.time.advance_ms(INVITE_TTL_MS + 1);
    assert!(rig.snap(1).await.party_invites.is_empty());
    let error = rig
        .act(1, ActionId::PartyAccept, Some(invite.to_string()))
        .await
        .unwrap_err();
    assert_eq!(code(error), ErrorCode::InviteExpired);
    // 틱이 치우고 받는 사람에게 알린다.
    let now = rig.now_ms().await;
    rig.store
        .run(move |state| tick(state, reading(now)))
        .await
        .unwrap();
    assert!(rig.events(1).await.iter().any(|body| matches!(
        body,
        EventBody::PartyInviteEnded {
            reason: InviteEnd::Expired,
            ..
        }
    )));
}

#[tokio::test]
async fn leaving_and_disbanding_tell_every_member() {
    let rig = rig(3);
    rig.join(0, 1).await;
    rig.join(0, 2).await;
    rig.act(2, ActionId::PartyLeave, None).await.unwrap();
    assert!(rig.snap(2).await.party.is_none());
    assert_eq!(rig.snap(1).await.party.unwrap().members.len(), 2);
    rig.act(0, ActionId::PartyDisband, None).await.unwrap();
    for who in [0, 1] {
        assert!(rig.snap(who).await.party.is_none());
        assert!(matches!(
            rig.events(who).await.last(),
            Some(EventBody::PartyUpdated { party: None })
        ));
    }
}

#[tokio::test]
async fn a_leader_offline_for_two_minutes_hands_over_and_thirty_minutes_removes() {
    let rig = rig(3);
    rig.join(0, 1).await;
    rig.join(0, 2).await;
    let t0 = rig.now_ms().await;
    // 모두 접속했다가 파티장(0)의 연결만 끊긴다.
    for who in [0, 1, 2] {
        seat(&rig, who)
            .run(move |state| super::connected(state, t0))
            .await
            .unwrap();
    }
    seat(&rig, 0)
        .run(move |state| super::disconnected(state, t0))
        .await
        .unwrap();
    assert!(!rig.snap(1).await.party.unwrap().members[0].online);
    rig.store
        .run(move |state| tick(state, reading(t0 + LEADER_GRACE_MS - 1)))
        .await
        .unwrap();
    assert_eq!(rig.snap(1).await.party.unwrap().leader, EntityId(IDS[0]));
    rig.store
        .run(move |state| tick(state, reading(t0 + LEADER_GRACE_MS)))
        .await
        .unwrap();
    assert_eq!(rig.snap(1).await.party.unwrap().leader, EntityId(IDS[1]));
    // 30분이 지나면 끊긴 멤버가 자동 탈퇴한다.
    rig.store
        .run(move |state| tick(state, reading(t0 + 30 * 60 * 1_000)))
        .await
        .unwrap();
    assert!(rig.snap(0).await.party.is_none());
    assert_eq!(rig.snap(1).await.party.unwrap().members.len(), 2);
}

#[tokio::test]
async fn a_second_connection_keeps_the_member_online_until_the_last_one_closes() {
    let rig = rig(2);
    rig.join(0, 1).await;
    let t0 = rig.now_ms().await;
    let who = seat(&rig, 1);
    for _ in 0..2 {
        who.run(move |state| super::connected(state, t0))
            .await
            .unwrap();
    }
    who.run(move |state| super::disconnected(state, t0))
        .await
        .unwrap();
    assert!(rig.snap(0).await.party.unwrap().members[1].online);
    who.run(move |state| super::disconnected(state, t0))
        .await
        .unwrap();
    assert!(!rig.snap(0).await.party.unwrap().members[1].online);
}

#[test]
fn a_restart_marks_everyone_offline_from_the_save_time() {
    let mut state = world(2);
    create(&mut state.parties, EntityId(IDS[0])).unwrap();
    restored(&mut state.parties, 5_000);
    let member = state.parties.parties[0].members[0];
    assert_eq!(member.presence, Presence::Offline { since_ms: 5_000 });
    // 이미 끊겨 있던 멤버는 처음 끊긴 시각을 지킨다.
    restored(&mut state.parties, 9_000);
    assert_eq!(
        state.parties.parties[0].members[0].presence,
        Presence::Offline { since_ms: 5_000 }
    );
}

/// 틱 시험용 시계 값: 게임 시각은 이 시험들이 보지 않는다.
fn reading(server_time_ms: u64) -> ClockReading {
    ClockReading {
        game_time: GameTime(63_189_600),
        time_scale: 6.0,
        server_time_ms,
    }
}
