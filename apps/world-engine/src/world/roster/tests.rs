//! 플레이어 격리 (D-185, #512): 두 캐릭터가 한 월드에서 서로의 상태를 보거나 바꾸지 못한다.

use std::sync::Arc;
use std::time::Duration;

use living_world_domain::EntityId;
use living_world_domain::ids::{AccountId, ItemId, LocationId};
use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{
    ActionId, ActionRequest, ErrorCode, IdempotencyKey, Snapshot, StateVersion,
};
use tokio::time::timeout;

use super::{Caller, Personal, Player, Seat, SignupError, SignupPolicy};
use crate::clock::{ManualTime, ScaledClock};
use crate::world::errors::WorldError;
use crate::world::repository::{WorldStore, builtin_state};
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;
use crate::world::usecase::{act, settle, snapshot};

const START: u64 = 63_189_600;
const SECOND: u64 = 2_000_001;

struct Rig {
    store: WorldStore,
    clock: Arc<ScaledClock>,
    time: Arc<ManualTime>,
    first: u64,
}

impl Rig {
    fn seat(&self, who: &str) -> Seat {
        Seat::new(&self.store, &player(who))
    }

    async fn snapshot(&self, who: &str) -> Snapshot {
        snapshot(self.seat(who), self.clock.clone(), Default::default())
            .await
            .unwrap()
    }

    async fn go(&self, who: &str, target: &str, key: &str) -> Result<(), WorldError> {
        let version = self.snapshot(who).await.state_version.0;
        act(
            self.seat(who),
            self.clock.clone(),
            request(ActionId::MoveToLocation, Some(target), version, key),
        )
        .await
        .map(drop)
    }

    async fn position(&self, who: &str) -> Position {
        self.seat(who)
            .run(|state| state.character.position.clone())
            .await
            .unwrap()
    }
}

fn player(name: &str) -> Player {
    Player {
        caller: Caller::Account(account(name)),
        character: None,
    }
}

fn request(action: ActionId, target: Option<&str>, version: u64, key: &str) -> ActionRequest {
    ActionRequest {
        action_id: action,
        target_id: target.map(Into::into),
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

fn account(name: &str) -> AccountId {
    AccountId::new(name)
}

/// 소유 없는 첫 캐릭터(레온) 하나와, `bea` 계정이 소유한 두 번째 캐릭터가 있는 월드. 첫 캐릭터는 `ana` 에게 묶는다.
fn two_characters() -> (WorldState, u64) {
    let mut state = builtin_state().unwrap();
    state.map.locations[1].point.y = 68.0;
    let first = state.character.id.0;
    let mut other = builtin_state().unwrap();
    other.character.id = EntityId(SECOND);
    other.character.name = "베아".into();
    assert!(state.admit(Personal::of(other), Some(account("bea"))));
    state.roster.set_owner(first, Some(account("ana")));
    (state, first)
}

fn rig() -> Rig {
    let (state, first) = two_characters();
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), 6.0));
    Rig {
        store: WorldStore::spawn(state),
        clock,
        time,
        first,
    }
}

fn code(error: WorldError) -> ErrorCode {
    match error {
        WorldError::Rejected(error) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

#[test]
fn activating_swaps_the_personal_state_back_and_forth_without_loss() {
    let (mut state, first) = two_characters();
    state.character.gold = 11;
    state.state_version = StateVersion(7);
    assert!(state.activate(SECOND));
    assert_eq!(
        (state.roster.active(), state.character.name.as_str()),
        (SECOND, "베아")
    );
    state.character.gold = 22;
    assert_eq!(
        state.state_version,
        StateVersion(1).max(state.state_version)
    );
    assert!(state.activate(first));
    assert_eq!(
        (state.character.gold, state.state_version),
        (11, StateVersion(7))
    );
    assert!(state.activate(SECOND));
    assert_eq!(state.character.gold, 22);
    assert!(!state.activate(404));
}

#[test]
fn access_follows_ownership() {
    let (state, first) = two_characters();
    let roster = &state.roster;
    // 자기 캐릭터: 번호를 주든 안 주든.
    assert_eq!(roster.resolve(&player("ana").caller, None), Ok(first));
    assert_eq!(
        roster.resolve(&player("bea").caller, Some(SECOND)),
        Ok(SECOND)
    );
    // 남의 캐릭터와 없는 캐릭터는 같은 답이다 (있는지 알려 주지 않는다).
    for (who, requested) in [("ana", SECOND), ("bea", first), ("ana", 404)] {
        assert_eq!(
            roster.resolve(&player(who).caller, Some(requested)),
            Err(super::AccessError::Forbidden)
        );
    }
    // 캐릭터가 없는 계정, 소유가 정해진 월드의 세션 없는 요청.
    assert_eq!(
        roster.resolve(&player("cho").caller, None),
        Err(super::AccessError::NoCharacter)
    );
    assert_eq!(
        roster.resolve(&Caller::Legacy, Some(first)),
        Err(super::AccessError::Forbidden)
    );
}

#[test]
fn a_session_less_request_keeps_the_single_player_contract() {
    let state = builtin_state().unwrap();
    let only = state.character.id.0;
    assert_eq!(state.roster.resolve(&Caller::Legacy, None), Ok(only));
    assert_eq!(state.roster.resolve(&Caller::Legacy, Some(only)), Ok(only));
    // 계정 세션은 소유 없는 캐릭터를 만질 수 없다 (먼저 접속한 사람이 가져가지 못한다).
    assert!(
        state
            .roster
            .resolve(&player("ana").caller, Some(only))
            .is_err()
    );
}

#[tokio::test]
async fn another_characters_snapshot_and_actions_are_forbidden() {
    let rig = rig();
    let intruder = Player {
        caller: Caller::Account(account("ana")),
        character: Some(SECOND),
    };
    let seat = Seat::new(&rig.store, &intruder);
    let error = snapshot(seat.clone(), rig.clock.clone(), Default::default())
        .await
        .unwrap_err();
    assert_eq!(code(error), ErrorCode::Forbidden);
    let error = act(
        seat,
        rig.clock.clone(),
        request(ActionId::MoveToLocation, Some("north_forest"), 1, "k"),
    )
    .await
    .unwrap_err();
    assert_eq!(code(error), ErrorCode::Forbidden);
    // 거절된 요청은 아무 상태도 바꾸지 않았다.
    assert!(matches!(rig.position("bea").await, Position::AtNode { .. }));
}

#[tokio::test]
async fn each_player_sees_only_their_own_character() {
    let rig = rig();
    let (ana, bea) = (rig.snapshot("ana").await, rig.snapshot("bea").await);
    assert_ne!(ana.character.name, bea.character.name);
    assert_eq!(bea.character.name, "베아");
}

#[tokio::test]
async fn two_players_moving_at_once_do_not_mix_state() {
    let rig = rig();
    let start = rig.position("bea").await;
    let (a, b) = tokio::join!(
        rig.go("ana", "north_forest", "a-1"),
        rig.go("bea", "north_forest", "b-1")
    );
    a.unwrap();
    b.unwrap();
    // 두 예약 작업이 각자의 것으로 남고, 한쪽의 취소가 다른 쪽을 지우지 않는다.
    let owners = rig
        .store
        .run(|state| {
            state
                .jobs
                .entries()
                .into_iter()
                .filter(|job| job.kind == JobKind::MoveArrival)
                .map(|job| job.owner)
                .collect::<Vec<_>>()
        })
        .await
        .unwrap();
    assert_eq!(owners.len(), 2);
    assert!(owners.contains(&Some(rig.first)) && owners.contains(&Some(SECOND)));
    rig.seat("bea")
        .run(|state| state.jobs.cancel(JobKind::MoveArrival))
        .await
        .unwrap();
    let left = rig
        .store
        .run(|state| {
            state
                .jobs
                .entries()
                .into_iter()
                .filter(|job| job.kind == JobKind::MoveArrival)
                .map(|job| job.owner)
                .collect::<Vec<_>>()
        })
        .await
        .unwrap();
    assert_eq!(left, [Some(rig.first)]);
    // 시간이 지나면 ana 의 도착만 ana 에게 일어난다.
    rig.time.advance_seconds(3_600);
    settle(&rig.store, rig.clock.clone()).await.unwrap();
    assert_eq!(
        rig.position("ana").await,
        Position::AtNode {
            location: LocationId::new("north_forest")
        }
    );
    // 취소된 bea 의 도착은 일어나지 않았다.
    let bea = rig.position("bea").await;
    assert_ne!(bea, start);
    assert!(!matches!(bea, Position::AtNode { .. }));
}

#[tokio::test]
async fn bag_changes_stay_with_their_character() {
    let rig = rig();
    for who in ["ana", "bea"] {
        rig.seat(who)
            .run(|state| {
                let def = state.catalog.items[0].clone();
                state.character.inventory.try_add(&def, 3).unwrap();
            })
            .await
            .unwrap();
    }
    let item = rig
        .seat("ana")
        .run(|state| state.catalog.items[0].id.0.clone())
        .await
        .unwrap();
    let version = rig.snapshot("ana").await.state_version.0;
    let mut discard = request(ActionId::DiscardItem, Some(&item), version, "d-1");
    discard.count = Some(2);
    act(rig.seat("ana"), rig.clock.clone(), discard)
        .await
        .unwrap();
    let count_of = |who: &'static str| {
        let seat = rig.seat(who);
        let item = ItemId::new(item.clone());
        async move {
            seat.run(move |state| state.character.inventory.count(&item))
                .await
                .unwrap()
        }
    };
    let (ana, bea) = (count_of("ana").await, count_of("bea").await);
    assert_eq!(ana + 2, bea);
}

#[tokio::test]
async fn one_idempotency_key_means_one_thing_per_character() {
    let rig = rig();
    rig.go("ana", "north_forest", "same-key").await.unwrap();
    // 다른 캐릭터가 같은 키를 써도 그 캐릭터의 새 요청이다 (첫 응답을 돌려받지 않는다).
    rig.go("bea", "north_forest", "same-key").await.unwrap();
    let moving = rig
        .store
        .run(|state| {
            state
                .jobs
                .entries()
                .iter()
                .filter(|j| j.kind == JobKind::MoveArrival)
                .count()
        })
        .await
        .unwrap();
    assert_eq!(moving, 2);
}

#[test]
fn encounters_wait_in_line_for_their_battle_without_blocking_each_other() {
    let (mut state, first) = two_characters();
    state.roster.queue_launch(SECOND);
    state.roster.queue_launch(first);
    state.roster.queue_launch(SECOND);
    assert_eq!(state.roster.next_launch(), Some(SECOND));
    assert_eq!(state.roster.next_launch(), Some(first));
    assert_eq!(state.roster.next_launch(), None);
}

#[tokio::test]
async fn the_actor_returns_to_the_primary_character_between_jobs() {
    let rig = rig();
    rig.seat("bea").run(|_| ()).await.unwrap();
    let active = rig.store.run(|state| state.roster.active()).await.unwrap();
    assert_eq!(active, rig.first);
}

fn newcomer(id: u64) -> Personal {
    let mut other = builtin_state().unwrap();
    other.character.id = EntityId(id);
    Personal::of(other)
}

#[test]
fn signup_stops_at_capacity_and_when_closed_but_restoring_ignores_both() {
    let (mut state, _) = two_characters();
    state.roster.set_signup(SignupPolicy {
        open: true,
        max_players: 3,
    });
    assert_eq!(
        state.admit_new(newcomer(3_000_001), Some(account("cy"))),
        Ok(true)
    );
    assert_eq!(
        state.admit_new(newcomer(3_000_002), Some(account("di"))),
        Err(SignupError::Full)
    );
    state.roster.set_signup(SignupPolicy {
        open: false,
        max_players: 99,
    });
    assert_eq!(
        state.admit_new(newcomer(3_000_002), None),
        Err(SignupError::Closed)
    );
    // 저장본 복원 경로(`admit`)는 정원·스위치를 보지 않는다.
    assert!(state.admit(newcomer(3_000_003), None));
    assert_eq!(state.roster.ids().count(), 4);
    assert!(!state.roster.contains(3_000_002));
}

#[test]
fn signup_rejections_carry_the_wire_codes() {
    for (error, code) in [
        (SignupError::Closed, ErrorCode::SignupClosed),
        (SignupError::Full, ErrorCode::WorldFull),
    ] {
        let WorldError::Rejected(rejection) = error.rejection(StateVersion(4)) else {
            panic!("rejected");
        };
        assert_eq!(rejection.code, code);
    }
}

#[tokio::test]
async fn a_newer_connection_supersedes_the_older_one_but_not_other_characters() {
    let (mut state, first) = two_characters();
    let mut old = state.roster.connect(first);
    assert!(old.first);
    let mut other = state.roster.connect(SECOND);
    assert!(other.first, "다른 캐릭터의 연결은 따로 센다");
    let mut newer = state.roster.connect(first);
    assert!(
        !newer.first,
        "같은 캐릭터의 두 번째 연결은 첫 연결이 아니다"
    );
    old.lease.superseded().await;
    for lease in [&mut newer.lease, &mut other.lease] {
        let waited = timeout(Duration::from_millis(20), lease.superseded());
        assert!(waited.await.is_err(), "밀려나지 않았다");
    }
}

#[test]
fn presence_follows_one_counter_per_character_across_a_replacement() {
    let (mut state, first) = two_characters();
    let roster = &mut state.roster;
    roster.connect(first);
    roster.connect(first);
    roster.connect(SECOND);
    // 교체: 이전 연결이 나중에 닫혀도 새 연결이 남아 있어 오프라인이 아니다.
    assert!(!roster.disconnect(first));
    assert!(roster.is_connected(first));
    assert!(roster.disconnect(first), "마지막 연결이 닫히면 오프라인");
    assert!(!roster.is_connected(first));
    assert!(roster.is_connected(SECOND));
    assert!(!roster.disconnect(first), "없는 연결을 닫아도 아무 일 없다");
    // 장부가 지워진 뒤 다시 열면 새 첫 연결이다.
    assert!(roster.connect(first).first);
}
