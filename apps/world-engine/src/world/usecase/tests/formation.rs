//! 전술 진형 `set_formation` (SRV-128, design/28): 검증·저장·편성 변경 정리·전투 시작 위치·던전·해제.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::unit::{FormationCell, Unit, UnitKind, UnitStatus};
use living_world_protocol::{
    ActionId, ActionRequest, ErrorCode, EventBody, EventSeq, FormationRequest, Snapshot,
    StateChangeCause,
};
use living_world_rules::battle::{BattleSetup, Side, start_battle};

use super::dungeon::{at_entrance, enter};
use super::fixture::{Fixture, fixture, request};
use super::variants::meet;
use crate::world::errors::WorldError;
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::snapshot;

const STATS: Attributes = Attributes {
    max_hp: 30,
    max_mp: 0,
    attack: 5,
    defense: 2,
    accuracy: 5,
    evasion: 2,
};

fn unit(id: u64, status: UnitStatus) -> Unit {
    Unit {
        id: EntityId(id),
        name: "병사".to_owned(),
        kind: UnitKind::Mercenary,
        stats: STATS,
        hp: 30,
        status,
        growth: Default::default(),
        upkeep: Default::default(),
        sheet: Default::default(),
    }
}

fn cell(unit: u64, col: u32, row: u32) -> FormationCell {
    FormationCell {
        unit_id: EntityId(unit),
        col,
        row,
    }
}

/// 부대 유닛 11·12(준비)와 13(부상), 보류 개체 100 이 있는 월드.
async fn world() -> Fixture {
    let f = fixture();
    f.store
        .run(|state| {
            state.character.level = 5;
            state.army.try_add(unit(11, UnitStatus::Ready)).unwrap();
            state.army.try_add(unit(12, UnitStatus::Ready)).unwrap();
            state.army.try_add(unit(13, UnitStatus::Injured)).unwrap();
            state.pending.hold(unit(100, UnitStatus::Ready)).unwrap();
        })
        .await
        .unwrap();
    f
}

async fn player_id(f: &Fixture) -> u64 {
    f.store.run(|state| state.character.id.0).await.unwrap()
}

async fn set(f: &Fixture, cells: Vec<FormationCell>, key: &str) -> Result<(), WorldError> {
    let version = f.version().await.0;
    let mut req: ActionRequest = request(ActionId::SetFormation, None, version, key);
    req.formation = Some(FormationRequest { cells });
    f.act(req).await
}

async fn snap(f: &Fixture) -> Snapshot {
    snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap()
}

fn code(error: WorldError) -> ErrorCode {
    match error {
        WorldError::Rejected(api) => api.code,
        other => panic!("{other:?}"),
    }
}

/// 이번 전투의 아군 시작 위치 `(ID, x, y)` (참가 순서).
async fn start_positions(f: &Fixture) -> (BattleSetup, Vec<(u64, f64, f64)>) {
    let setup: BattleSetup = f
        .store
        .run(|state| {
            meet(state, "wolf", 5_000_001, 1);
            prepare(state).expect("조우가 있다").setup
        })
        .await
        .unwrap();
    let state = start_battle(setup.clone()).unwrap();
    let at = state
        .units
        .iter()
        .filter(|u| u.side == Side::Allied)
        .map(|u| (u.id.0, u.position.x, u.position.y))
        .collect();
    (setup, at)
}

#[tokio::test]
async fn a_fresh_world_offers_the_action_and_shows_the_grid_with_no_cells() {
    let f = world().await;
    let view = snap(&f).await;
    assert!(view.available_actions.contains(&ActionId::SetFormation));
    let formation = view.formation.expect("격자를 알려 준다");
    assert_eq!(
        (
            formation.grid.cols,
            formation.grid.rows,
            formation.grid.cell
        ),
        (12, 8, 4)
    );
    assert_eq!(formation.grid.allowed.len(), 24);
    assert!(formation.cells.is_empty());
}

#[tokio::test]
async fn setting_a_formation_replaces_it_whole_and_clearing_resets_it() {
    let f = world().await;
    let me = player_id(&f).await;
    let before = f.version().await.0;
    set(
        &f,
        vec![cell(me, 1, 1), cell(11, 2, 3), cell(12, 4, 6)],
        "a",
    )
    .await
    .unwrap();
    assert_eq!(f.version().await.0, before + 1);
    let view = snap(&f).await.formation.unwrap();
    assert_eq!(
        view.cells,
        vec![cell(me, 1, 1), cell(11, 2, 3), cell(12, 4, 6)]
    );
    // 전체 교체: 한 칸만 보내면 그것만 남는다.
    set(&f, vec![cell(11, 3, 3)], "b").await.unwrap();
    assert_eq!(
        snap(&f).await.formation.unwrap().cells,
        vec![cell(11, 3, 3)]
    );
    // 해제.
    set(&f, Vec::new(), "c").await.unwrap();
    assert!(snap(&f).await.formation.unwrap().cells.is_empty());
    let events = f.store.run(|s| s.events.since(EventSeq(0))).await.unwrap();
    let causes: Vec<_> = events
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::StateChanged {
                cause: StateChangeCause::FormationSet { cells },
            } => Some(*cells),
            _ => None,
        })
        .collect();
    assert_eq!(causes, vec![3, 1, 0]);
}

#[tokio::test]
async fn invalid_input_is_rejected_whole_and_changes_nothing() {
    let f = world().await;
    let me = player_id(&f).await;
    set(&f, vec![cell(me, 1, 1)], "ok").await.unwrap();
    let version = f.version().await;
    let bad: [Vec<FormationCell>; 6] = [
        vec![cell(11, 1, 2), cell(777, 2, 2)], // 모르는 유닛
        vec![cell(11, 1, 2), cell(100, 2, 2)], // 보류 개체는 편성 밖
        vec![cell(11, 1, 2), cell(12, 5, 2)],  // 허용 칸 밖(열)
        vec![cell(11, 0, 2)],                  // 도주 구역 칸
        vec![cell(11, 2, 2), cell(12, 2, 2)],  // 같은 칸 둘
        vec![cell(11, 2, 2), cell(11, 3, 3)],  // 같은 유닛 둘
    ];
    for (index, cells) in bad.into_iter().enumerate() {
        let error = set(&f, cells, &format!("bad{index}")).await.unwrap_err();
        assert_eq!(code(error), ErrorCode::InvalidAction, "case {index}");
    }
    assert_eq!(f.version().await, version);
    assert_eq!(
        snap(&f).await.formation.unwrap().cells,
        vec![cell(me, 1, 1)]
    );
}

#[tokio::test]
async fn a_request_without_a_formation_body_is_invalid() {
    let f = world().await;
    let version = f.version().await.0;
    let error = f
        .act(request(ActionId::SetFormation, None, version, "none"))
        .await
        .unwrap_err();
    assert_eq!(code(error), ErrorCode::InvalidAction);
}

#[tokio::test]
async fn releasing_a_unit_drops_its_cell_and_a_stale_entry_is_ignored() {
    let f = world().await;
    let me = player_id(&f).await;
    set(
        &f,
        vec![cell(me, 1, 1), cell(11, 2, 2), cell(12, 3, 3)],
        "a",
    )
    .await
    .unwrap();
    let version = f.version().await.0;
    f.act(request(ActionId::ReleaseUnit, Some("11"), version, "r"))
        .await
        .unwrap();
    assert_eq!(
        snap(&f).await.formation.unwrap().cells,
        vec![cell(me, 1, 1), cell(12, 3, 3)]
    );
    // 다른 길로 빠진 유닛(저장본에 남은 항목)은 스냅샷에서 가리고 전투 시작에서 쓰지 않는다.
    f.store
        .run(|state| {
            state.formation.push(cell(11, 4, 4));
        })
        .await
        .unwrap();
    assert_eq!(snap(&f).await.formation.unwrap().cells.len(), 2);
    let (setup, _) = start_positions(&f).await;
    assert!(setup.formation.iter().all(|c| c.unit_id.0 != 11));
}

#[tokio::test]
async fn units_that_cannot_fight_keep_their_cell_but_are_skipped_at_battle_start() {
    let f = world().await;
    let me = player_id(&f).await;
    // 13 은 부상이라 이번 전투에 나가지 못한다. 칸은 저장·노출되고 전투 입력에서만 빠진다 (D-086 C).
    set(
        &f,
        vec![cell(me, 1, 1), cell(12, 2, 2), cell(13, 3, 3)],
        "a",
    )
    .await
    .unwrap();
    assert_eq!(snap(&f).await.formation.unwrap().cells.len(), 3);
    let (setup, at) = start_positions(&f).await;
    assert_eq!(setup.formation, vec![cell(me, 1, 1), cell(12, 2, 2)]);
    assert!(at.iter().all(|(id, ..)| *id != 13));
    // 회복하면 저장된 칸이 다시 쓰인다.
    f.store
        .run(|state| {
            state.battle = None;
            state.encounter = None;
            let healed = unit(13, UnitStatus::Ready);
            if let Some(u) = state.army.get_mut(EntityId(13)) {
                *u = healed;
            }
        })
        .await
        .unwrap();
    let (setup, at) = start_positions(&f).await;
    assert_eq!(setup.formation.len(), 3);
    assert!(
        at.iter()
            .any(|&(id, x, y)| id == 13 && (x, y) == (14.0, 14.0))
    );
}

#[tokio::test]
async fn the_saved_formation_decides_where_the_party_starts() {
    let f = world().await;
    let me = player_id(&f).await;
    set(&f, vec![cell(me, 4, 6), cell(11, 1, 1)], "a")
        .await
        .unwrap();
    let (_, at) = start_positions(&f).await;
    assert_eq!(at[0], (me, 18.0, 26.0));
    assert_eq!(at[1], (11, 6.0, 6.0));
    // 놓지 않은 유닛 12 는 남은 칸의 처음 (col 1, row 2).
    assert_eq!(at[2], (12, 6.0, 10.0));
}

#[tokio::test]
async fn a_world_that_never_set_a_formation_starts_like_before() {
    let f = world().await;
    let (setup, at) = start_positions(&f).await;
    assert!(setup.formation.is_empty());
    assert!(at.iter().all(|(_, x, _)| *x == 6.0));
}

#[tokio::test]
async fn a_dungeon_combat_room_uses_the_same_formation() {
    let f = world().await;
    let me = player_id(&f).await;
    set(&f, vec![cell(me, 3, 2)], "a").await.unwrap();
    at_entrance(&f).await;
    enter(&f).await.unwrap();
    let setup: BattleSetup = f
        .store
        .run(|state| prepare(state).expect("조우가 있다").setup)
        .await
        .unwrap();
    assert_eq!(setup.formation, vec![cell(me, 3, 2)]);
    let state = start_battle(setup).unwrap();
    let mine = state.units.iter().find(|u| u.id.0 == me).unwrap();
    assert_eq!((mine.position.x, mine.position.y), (14.0, 10.0));
}
