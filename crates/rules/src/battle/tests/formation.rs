//! 전술 진형: 시작 위치 배치·허용 칸 검증·진형 없음 회귀 (design/28, D-050~D-052).

use living_world_domain::EntityId;
use living_world_domain::unit::{FormationCell, GridCell};

use super::fixtures::*;
use crate::battle::*;

fn cell(unit: u64, col: u32, row: u32) -> FormationCell {
    FormationCell {
        unit_id: EntityId(unit),
        col,
        row,
    }
}

/// 플레이어(1) + 아군 `allies - 1` 명(ID 10~) 대 적 한 마리.
fn setup(allies: u64) -> BattleSetup {
    let mut parts = vec![participant(1, Side::Allied, true, stats(120, 12, 8))];
    parts.extend((1..allies).map(|i| participant(10 + i, Side::Allied, false, stats(60, 9, 6))));
    parts.push(participant(100, Side::Hostile, false, stats(40, 9, 6)));
    BattleSetup::new(BattleId(1), 7, parts)
}

fn positions(setup: BattleSetup) -> Vec<(u64, f64, f64)> {
    let state = start_battle(setup).unwrap();
    state
        .units
        .iter()
        .map(|u| (u.id.0, u.position.x, u.position.y))
        .collect()
}

#[test]
fn no_formation_keeps_the_even_column_at_the_spawn_margin() {
    let at = positions(setup(3));
    assert_eq!(at[0], (1, 6.0, 32.0 / 4.0));
    assert_eq!(at[1], (11, 6.0, 32.0 * 2.0 / 4.0));
    assert_eq!(at[2], (12, 6.0, 32.0 * 3.0 / 4.0));
    assert_eq!(at[3], (100, 42.0, 16.0));
}

#[test]
fn entries_for_nobody_on_the_team_leave_the_old_layout() {
    let mut with = setup(3);
    with.formation = vec![cell(999, 2, 2), cell(100, 3, 3)];
    assert_eq!(positions(with), positions(setup(3)));
}

#[test]
fn placed_units_start_at_the_cell_centre_and_others_fill_free_cells_in_order() {
    let mut s = setup(4);
    s.formation = vec![cell(1, 1, 1), cell(12, 4, 6)];
    let at = positions(s);
    assert_eq!(at[0], (1, 6.0, 6.0));
    // 놓지 않은 유닛 11·13 → 남은 칸 col 1 행 2, 행 3 (놓은 칸 (1,1) 은 건너뜀)
    assert_eq!(at[1], (11, 6.0, 10.0));
    assert_eq!(at[2], (12, 18.0, 26.0));
    assert_eq!(at[3], (13, 6.0, 14.0));
    assert_eq!(at[4], (100, 42.0, 16.0));
}

#[test]
fn enemy_layout_is_unchanged_by_a_formation() {
    let mut s = setup(2);
    s.formation = vec![cell(1, 4, 1)];
    let at = positions(s);
    assert_eq!(*at.last().unwrap(), (100, 42.0, 16.0));
}

#[test]
fn the_allowed_zone_is_col_1_to_4_and_row_1_to_6() {
    let config = BattleConfig::default();
    let allowed = allowed_cells(&config);
    assert_eq!(allowed.len(), 24);
    assert_eq!(allowed[0], GridCell { col: 1, row: 1 });
    assert_eq!(allowed[23], GridCell { col: 4, row: 6 });
    for col in 0..12 {
        for row in 0..8 {
            let ok = (1..=4).contains(&col) && (1..=6).contains(&row);
            let at = GridCell { col, row };
            assert_eq!(allowed.contains(&at), ok, "{col},{row}");
            let result = validate_formation(
                &config,
                &[FormationCell {
                    unit_id: EntityId(1),
                    col,
                    row,
                }],
            );
            assert_eq!(result.is_ok(), ok, "{col},{row}");
        }
    }
}

#[test]
fn invalid_input_is_rejected_by_validation_and_by_start() {
    let config = BattleConfig::default();
    assert_eq!(
        validate_formation(&config, &[cell(1, 1, 1), cell(2, 1, 1)]),
        Err(FormationError::DuplicateCell { col: 1, row: 1 })
    );
    assert_eq!(
        validate_formation(&config, &[cell(1, 1, 1), cell(1, 2, 2)]),
        Err(FormationError::DuplicateUnit(EntityId(1)))
    );
    assert_eq!(
        validate_formation(&config, &[cell(1, 5, 1)]),
        Err(FormationError::NotAllowed { col: 5, row: 1 })
    );
    let mut s = setup(2);
    s.formation = vec![cell(1, 0, 1)];
    assert_eq!(
        start_battle(s).err(),
        Some(BattleError::Formation(FormationError::NotAllowed {
            col: 0,
            row: 1
        }))
    );
}

#[test]
fn thirteen_units_fit_and_more_than_the_zone_holds_are_rejected() {
    let state = start_battle(setup(13)).map(|_| ());
    assert!(state.is_ok());
    let mut full = setup(13);
    full.formation = vec![cell(1, 4, 6)];
    let at = positions(full);
    let mut seen: Vec<(i64, i64)> = at
        .iter()
        .filter(|(id, ..)| *id != 100)
        .map(|(_, x, y)| (*x as i64, *y as i64))
        .collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), 13, "겹치는 칸 없음");
    let mut over = setup(25);
    over.formation = vec![cell(1, 1, 1)];
    assert_eq!(
        start_battle(over).err(),
        Some(BattleError::Formation(FormationError::NoRoom))
    );
}

#[test]
fn every_allowed_cell_starts_outside_the_flee_zone_and_far_from_the_enemy() {
    let config = BattleConfig::default();
    for at in allowed_cells(&config) {
        let mut s = setup(1);
        s.formation = vec![cell(1, at.col, at.row)];
        let state = start_battle(s).unwrap();
        let me = state.units[0].position;
        assert!(!config.in_flee_zone(me), "{at:?}");
        assert!(me.distance(state.units[1].position) >= 20.0, "{at:?}");
    }
}

#[test]
fn front_and_back_cells_both_play_out_deterministically() {
    for (col, row) in [(1, 3), (4, 3)] {
        let run = || {
            let mut s = setup(1);
            s.formation = vec![cell(1, col, row)];
            let (state, ticks) = replay(s, &[]).unwrap();
            (state.tick, state.outcome, ticks.len())
        };
        assert_eq!(run(), run(), "{col},{row}");
    }
}

#[test]
fn the_rule_version_counts_the_formation_input() {
    assert!(start_battle(setup(1)).unwrap().rule_version() >= 14);
}
