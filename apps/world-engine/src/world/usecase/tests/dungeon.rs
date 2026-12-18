//! 던전 런 (design/22, SRV-97): 입장 조건, 방 진행(보물·함정·휴식), 런 중 잠금, 포기, 같은 시드 같은 결과.

use living_world_domain::ids::{LocationId, RoomId};
use living_world_domain::time::Position;
use living_world_protocol::{
    ActionId, ActionRequest, ErrorCode, EventBody, EventSeq, RoomKind, RoomResult, TrapChoice,
};
use living_world_rules::dungeon::resolve_room;

use super::fixture::{Fixture, fixture, request};
use crate::world::errors::WorldError;
use crate::world::usecase::snapshot;

const HIDDEN: &str = "hidden_abandoned_mine";
const MINE: &str = "abandoned_mine";

pub(super) async fn at_entrance(fx: &Fixture) {
    fx.store
        .run(|state| {
            let point = state
                .catalog
                .hidden_locations
                .iter()
                .find(|h| h.id.0 == HIDDEN)
                .unwrap()
                .point;
            state
                .character
                .discovered_places
                .push(LocationId::new(HIDDEN));
            state.character.position = Position::AtPoint { point };
        })
        .await
        .unwrap();
}

pub(super) async fn act(fx: &Fixture, mut req: ActionRequest) -> Result<(), WorldError> {
    req.expected_state_version = fx.version().await;
    fx.act(req).await
}

pub(super) fn code(result: Result<(), WorldError>) -> ErrorCode {
    match result {
        Err(WorldError::Rejected(error)) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

pub(super) async fn enter(fx: &Fixture) -> Result<(), WorldError> {
    act(fx, request(ActionId::EnterDungeon, Some(MINE), 0, "enter")).await
}

pub(super) async fn choose(fx: &Fixture, room: &str, key: &str) -> Result<(), WorldError> {
    act(fx, request(ActionId::ChooseRoom, Some(room), 0, key)).await
}

async fn trap(fx: &Fixture, choice: TrapChoice, key: &str) -> Result<(), WorldError> {
    let mut req = request(ActionId::ResolveTrap, None, 0, key);
    req.choice = Some(choice);
    act(fx, req).await
}

/// 전투 방을 이긴 것으로 친다 (전투 연결은 SRV-98).
async fn win_room(fx: &Fixture) {
    fx.store
        .run(|state| {
            let dungeon = state.catalog.dungeons[0].clone();
            resolve_room(&mut state.character, &dungeon).unwrap();
        })
        .await
        .unwrap();
}

pub(super) async fn bodies(fx: &Fixture) -> Vec<EventBody> {
    fx.store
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

pub(super) async fn snap(fx: &Fixture) -> living_world_protocol::Snapshot {
    snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap()
}

pub(super) async fn resolved(fx: &Fixture) -> Vec<(String, RoomResult)> {
    bodies(fx)
        .await
        .into_iter()
        .filter_map(|body| match body {
            EventBody::DungeonRoomResolved { room, result } => Some((room.0, result)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn entering_needs_a_discovered_entrance_and_standing_there() {
    let fx = fixture();
    assert_eq!(code(enter(&fx).await), ErrorCode::InvalidAction);
    at_entrance(&fx).await;
    let before = snap(&fx).await;
    assert_eq!(before.dungeon_entrances.len(), 1);
    assert!(before.available_actions.contains(&ActionId::EnterDungeon));
    // 알 수 없는 던전
    let unknown = request(ActionId::EnterDungeon, Some("nowhere"), 0, "x");
    assert_eq!(code(act(&fx, unknown).await), ErrorCode::TargetNotFound);
    enter(&fx).await.unwrap();
    let inside = snap(&fx).await;
    let dungeon = inside.dungeon.expect("던전 중이면 스냅샷에 있다");
    assert_eq!(dungeon.current_room.id.0, "room_1");
    // 전투가 닫혀 있고 방이 안 풀렸으면 같은 방에 다시 맞서는 선택지뿐이다 (D-072).
    assert_eq!(dungeon.next_choices.len(), 1);
    assert_eq!(dungeon.next_choices[0].room_id.0, "room_1");
    assert_eq!(dungeon.next_choices[0].kind, RoomKind::Combat);
    assert!(inside.dungeon_entrances.is_empty());
    assert_eq!(
        code(act(&fx, request(ActionId::EnterDungeon, Some(MINE), 0, "again")).await),
        ErrorCode::AlreadyInDungeon
    );
}

#[tokio::test]
async fn a_cleared_room_opens_the_next_choices_and_unknown_kinds_stay_hidden() {
    let fx = fixture();
    at_entrance(&fx).await;
    enter(&fx).await.unwrap();
    assert_eq!(
        code(choose(&fx, "room_2", "early").await),
        ErrorCode::RoomNotAvailable
    );
    win_room(&fx).await;
    let dungeon = snap(&fx).await.dungeon.unwrap();
    let kinds: Vec<_> = dungeon.next_choices.iter().map(|c| c.kind).collect();
    assert_eq!(kinds, vec![RoomKind::Unknown, RoomKind::Unknown]);
    assert!(
        dungeon
            .next_choices
            .iter()
            .all(|c| !c.label.contains("함정"))
    );
    assert_eq!(dungeon.cleared_rooms.len(), 1);
    // 이어지지 않은 방, 되돌아가기는 거절
    assert_eq!(
        code(choose(&fx, "room_5", "skip").await),
        ErrorCode::RoomNotAvailable
    );
    choose(&fx, "room_2", "c2").await.unwrap();
    assert_eq!(
        code(choose(&fx, "room_1", "back").await),
        ErrorCode::RoomNotAvailable
    );
}

#[tokio::test]
async fn a_treasure_room_pays_out_on_entry_once_with_the_dungeon_room_source() {
    let fx = fixture();
    at_entrance(&fx).await;
    enter(&fx).await.unwrap();
    win_room(&fx).await;
    choose(&fx, "room_2", "c2").await.unwrap();
    assert_eq!(
        resolved(&fx).await,
        vec![("room_2".to_owned(), RoomResult::Looted)]
    );
    let events = bodies(&fx).await;
    assert!(events.iter().all(|body| !matches!(
        body,
        EventBody::ItemGained { source, .. } if *source != living_world_protocol::ItemSource::DungeonRoom
    )));
    // 해결된 방이므로 다음 선택지가 바로 열린다. 같은 요청의 재전송은 두 번 정산하지 않는다.
    let dungeon = snap(&fx).await.dungeon.unwrap();
    assert_eq!(dungeon.next_choices.len(), 1);
    let version = fx.version().await.0;
    let before = bodies(&fx).await.len();
    let replay = request(ActionId::ChooseRoom, Some("room_2"), version - 1, "c2");
    let _ = fx.act(replay).await;
    assert_eq!(bodies(&fx).await.len(), before);
}

#[tokio::test]
async fn a_trap_can_be_ignored_or_attempted_and_never_kills() {
    let fx = fixture();
    at_entrance(&fx).await;
    enter(&fx).await.unwrap();
    win_room(&fx).await;
    choose(&fx, "room_3", "c3").await.unwrap();
    assert!(
        snap(&fx)
            .await
            .available_actions
            .contains(&ActionId::ResolveTrap)
    );
    assert_eq!(
        code(act(&fx, request(ActionId::ResolveTrap, None, 0, "nochoice")).await),
        ErrorCode::InvalidAction
    );
    fx.store.run(|state| state.character.hp = 1).await.unwrap();
    trap(&fx, TrapChoice::Attempt, "t").await.unwrap();
    let (room, result) = resolved(&fx).await.pop().unwrap();
    assert_eq!(room, "room_3");
    assert!(matches!(
        result,
        RoomResult::TrapDisarmed | RoomResult::TrapFailed
    ));
    let hp = fx.store.run(|state| state.character.hp).await.unwrap();
    assert!(hp >= 1, "HP 1 밑으로 내려가지 않는다");
    assert_eq!(
        code(trap(&fx, TrapChoice::Ignore, "again").await),
        ErrorCode::InvalidAction
    );
}

#[tokio::test]
async fn a_trap_ignored_costs_nothing_and_the_same_seed_gives_the_same_outcome() {
    async fn run_once() -> (RoomResult, u32) {
        let fx = fixture();
        at_entrance(&fx).await;
        enter(&fx).await.unwrap();
        win_room(&fx).await;
        choose(&fx, "room_3", "c3").await.unwrap();
        trap(&fx, TrapChoice::Attempt, "t").await.unwrap();
        let result = resolved(&fx).await.pop().unwrap().1;
        (result, fx.store.run(|s| s.character.hp).await.unwrap())
    }
    assert_eq!(run_once().await, run_once().await);

    let fx = fixture();
    at_entrance(&fx).await;
    enter(&fx).await.unwrap();
    win_room(&fx).await;
    choose(&fx, "room_3", "c3").await.unwrap();
    let hp = fx.store.run(|s| s.character.hp).await.unwrap();
    trap(&fx, TrapChoice::Ignore, "i").await.unwrap();
    assert_eq!(fx.store.run(|s| s.character.hp).await.unwrap(), hp);
    assert_eq!(
        resolved(&fx).await.pop().unwrap().1,
        RoomResult::TrapIgnored
    );
}

#[tokio::test]
async fn the_rest_room_heals_half_once_per_run() {
    let fx = fixture();
    at_entrance(&fx).await;
    enter(&fx).await.unwrap();
    // 휴식 방(room_5)까지 간 것으로 만든다.
    fx.store
        .run(|state| {
            let run = state.character.dungeon_run.as_mut().unwrap();
            run.current_room = RoomId::new("room_5");
            run.room_resolved = false;
            state.character.hp = 1;
        })
        .await
        .unwrap();
    assert!(
        snap(&fx)
            .await
            .available_actions
            .contains(&ActionId::UseRestRoom)
    );
    act(&fx, request(ActionId::UseRestRoom, None, 0, "r"))
        .await
        .unwrap();
    let hp = fx.store.run(|s| s.character.hp).await.unwrap();
    assert!(hp > 1);
    assert_eq!(resolved(&fx).await.pop().unwrap().1, RoomResult::Rested);
    assert_eq!(
        code(act(&fx, request(ActionId::UseRestRoom, None, 0, "r2")).await),
        ErrorCode::InvalidAction
    );
    assert!(snap(&fx).await.dungeon.unwrap().rest_used);
}

#[tokio::test]
async fn the_world_is_locked_during_a_run_and_leaving_ends_it_without_a_cooldown() {
    let fx = fixture();
    at_entrance(&fx).await;
    enter(&fx).await.unwrap();
    let inside = snap(&fx).await;
    for action in [
        ActionId::MoveToLocation,
        ActionId::Rest,
        ActionId::InvestigateSign,
    ] {
        let req = request(action, Some("gate"), 0, "lock");
        assert_eq!(code(act(&fx, req).await), ErrorCode::InvalidAction);
    }
    let buy = request(ActionId::BuyItem, Some("health_potion"), 0, "buy");
    assert_eq!(code(act(&fx, buy).await), ErrorCode::NotAtShop);
    assert!(!inside.available_actions.contains(&ActionId::MoveToLocation));
    assert!(inside.available_actions.contains(&ActionId::LeaveDungeon));
    act(&fx, request(ActionId::LeaveDungeon, None, 0, "leave"))
        .await
        .unwrap();
    let after = snap(&fx).await;
    assert!(after.dungeon.is_none());
    assert_eq!(after.dungeon_entrances.len(), 1);
    assert_eq!(after.dungeon_entrances[0].cooldown_until_seconds, None);
    assert_eq!(
        code(act(&fx, request(ActionId::LeaveDungeon, None, 0, "leave2")).await),
        ErrorCode::NotInDungeon
    );
    // 다시 입구부터 들어갈 수 있다 (런 번호가 늘어난다).
    enter_again(&fx).await;
}

async fn enter_again(fx: &Fixture) {
    act(fx, request(ActionId::EnterDungeon, Some(MINE), 0, "enter2"))
        .await
        .unwrap();
    let run = fx
        .store
        .run(|s| s.character.dungeon_run.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(run.run_id, 2);
    assert_eq!(run.current_room.0, "room_1");
}
