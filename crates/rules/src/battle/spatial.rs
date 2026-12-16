//! 전투 중 표적·인접 탐색용 공간 색인. 틱마다 새로 만들고(`rebuild`) 틱 안의 이동·피해·이탈만 갱신한다.
//! 결과는 전체 유닛을 훑던 옛 탐색과 같다: 거리가 같으면 앞선 유닛 인덱스가 이긴다.

use super::geometry::Vec2;
use super::state::Combatant;
use super::types::Side;

/// 칸 하나에 평균 이만큼의 유닛이 들도록 칸 크기를 잡는다.
const UNITS_PER_CELL: f64 = 2.0;
/// 칸의 한 변 하한 (단위).
const MIN_CELL: f64 = 2.0;
/// 칸 수가 유닛 수의 이 배수 + 여유를 넘지 않게 한다.
const MAX_CELLS_PER_UNIT: usize = 4;
const CELL_SLACK: usize = 64;
/// 칸 경계 비교 여유.
const BOUND_EPSILON: f64 = 1e-9;

/// 진영별 격자와 "가장 HP 가 낮은 유닛" 묶음.
#[derive(Debug, Clone)]
pub(super) struct SpatialIndex {
    live: bool,
    origin: Vec2,
    cell: f64,
    cols: usize,
    rows: usize,
    /// 진영(`side_slot`)별 칸 → 유닛 인덱스. 쓰러지거나 이탈한 유닛은 틱이 끝날 때까지 남을 수 있어 읽을 때 걸러낸다.
    grids: [Vec<Vec<usize>>; 2],
    /// 진영별 전투에 남은 유닛 중 HP 가 가장 낮은 유닛들 (HP 가 같은 것 모두).
    lowest: [Vec<usize>; 2],
    lowest_hp: [u32; 2],
}

impl SpatialIndex {
    pub(super) fn new() -> SpatialIndex {
        SpatialIndex {
            live: false,
            origin: Vec2::new(0.0, 0.0),
            cell: MIN_CELL,
            cols: 1,
            rows: 1,
            grids: [Vec::new(), Vec::new()],
            lowest: [Vec::new(), Vec::new()],
            lowest_hp: [0, 0],
        }
    }

    /// 틱 시작(명령 적용 뒤)에 전투에 남은 유닛으로 새로 만든다.
    pub(super) fn rebuild(&mut self, units: &[Combatant]) {
        let mut active = units.iter().filter(|u| u.is_active()).peekable();
        let count = active.clone().count();
        let (mut min, mut max) = (Vec2::new(0.0, 0.0), Vec2::new(0.0, 0.0));
        if let Some(first) = active.peek() {
            (min, max) = (first.position, first.position);
        }
        for unit in active {
            min = Vec2::new(min.x.min(unit.position.x), min.y.min(unit.position.y));
            max = Vec2::new(max.x.max(unit.position.x), max.y.max(unit.position.y));
        }
        let (width, height) = (max.x - min.x, max.y - min.y);
        let mut cell = (width * height * UNITS_PER_CELL / count.max(1) as f64)
            .sqrt()
            .max(MIN_CELL);
        let limit = count * MAX_CELLS_PER_UNIT + CELL_SLACK;
        let dims = |cell: f64| ((width / cell) as usize + 1, (height / cell) as usize + 1);
        while dims(cell).0 * dims(cell).1 > limit {
            cell *= 1.5;
        }
        (self.origin, self.cell) = (min, cell);
        (self.cols, self.rows) = dims(cell);
        for grid in &mut self.grids {
            grid.clear();
            grid.resize_with(self.cols * self.rows, Vec::new);
        }
        for (index, unit) in units.iter().enumerate().filter(|(_, u)| u.is_active()) {
            let slot = self.slot_of(unit.position);
            self.grids[side_slot(unit.side)][slot].push(index);
        }
        for side in [Side::Allied, Side::Hostile] {
            self.recompute_lowest(units, side);
        }
        self.live = true;
    }

    /// 이번 틱에 만들어 쓸 수 있는 상태인가.
    pub(super) fn is_live(&self) -> bool {
        self.live
    }

    /// 틱이 끝났다. 다음 `rebuild` 전에는 갱신·탐색을 하지 않는다.
    pub(super) fn retire(&mut self) {
        self.live = false;
    }

    /// 유닛이 `from` 에서 `to` 로 움직였다.
    pub(super) fn moved(&mut self, index: usize, side: Side, from: Vec2, to: Vec2) {
        if !self.live {
            return;
        }
        let (old, new) = (self.slot_of(from), self.slot_of(to));
        if old == new {
            return;
        }
        let grid = &mut self.grids[side_slot(side)];
        if let Some(at) = grid[old].iter().position(|&i| i == index) {
            grid[old].swap_remove(at);
        }
        grid[new].push(index);
    }

    /// `target` 이 피해를 받아 HP 가 줄었다 (`units` 에는 이미 반영돼 있다).
    pub(super) fn damaged(&mut self, units: &[Combatant], target: usize) {
        if !self.live {
            return;
        }
        let unit = &units[target];
        let slot = side_slot(unit.side);
        let in_group = self.lowest[slot].contains(&target);
        if !unit.is_active() {
            if in_group {
                self.lowest[slot].retain(|&i| i != target);
                if self.lowest[slot].is_empty() {
                    self.recompute_lowest(units, unit.side);
                }
            }
        } else if in_group || unit.hp < self.lowest_hp[slot] {
            self.lowest[slot] = vec![target];
            self.lowest_hp[slot] = unit.hp;
        } else if unit.hp == self.lowest_hp[slot] {
            self.lowest[slot].push(target);
        }
    }

    /// 한 유닛이 전투를 떠났다 (이탈).
    pub(super) fn left(&mut self, units: &[Combatant], side: Side) {
        if self.live {
            self.recompute_lowest(units, side);
        }
    }

    /// `side` 진영의 유닛 중 `center` 에서 `radius` 안에 전투에 남은 유닛이 `except` 말고 있는가.
    pub(super) fn any_within(
        &self,
        units: &[Combatant],
        side: Side,
        center: Vec2,
        radius: f64,
        except: Option<usize>,
    ) -> bool {
        let (cx, cy) = self.cell_of(center);
        let reach = (radius / self.cell).ceil() as usize;
        let grid = &self.grids[side_slot(side)];
        for y in cy.saturating_sub(reach)..=(cy + reach).min(self.rows - 1) {
            for x in cx.saturating_sub(reach)..=(cx + reach).min(self.cols - 1) {
                let found = grid[y * self.cols + x].iter().any(|&i| {
                    Some(i) != except
                        && units[i].is_active()
                        && units[i].position.distance(center) <= radius
                });
                if found {
                    return true;
                }
            }
        }
        false
    }

    /// `side` 진영의 전투에 남은 유닛 중 `anchor` 에서 가장 가까운 것. 거리가 같으면 앞선 인덱스.
    pub(super) fn nearest(&self, units: &[Combatant], side: Side, anchor: Vec2) -> Option<usize> {
        let grid = &self.grids[side_slot(side)];
        let (cx, cy) = self.cell_of(anchor);
        let mut best: Option<(usize, f64)> = None;
        let max_ring = self.cols.max(self.rows);
        for ring in 0..=max_ring {
            // 이 고리의 칸은 `anchor` 에서 최소 `(ring - 1)·cell` 떨어져 있다.
            let bound = ring.saturating_sub(1) as f64 * self.cell;
            if best.is_some_and(|(_, d)| bound > d + BOUND_EPSILON) {
                break;
            }
            for_ring(cx, cy, ring, self.cols, self.rows, |x, y| {
                for &i in &grid[y * self.cols + x] {
                    consider(units, i, anchor, &mut best);
                }
            });
        }
        best.map(|(i, _)| i)
    }

    /// `side` 진영에서 HP 가 가장 낮은 유닛들 중 `from` 에서 가장 가까운 것 (거리가 같으면 앞선 인덱스).
    pub(super) fn lowest_hp_nearest(
        &self,
        units: &[Combatant],
        side: Side,
        from: Vec2,
    ) -> Option<usize> {
        let mut best: Option<(usize, f64)> = None;
        for &i in &self.lowest[side_slot(side)] {
            consider(units, i, from, &mut best);
        }
        best.map(|(i, _)| i)
    }

    fn recompute_lowest(&mut self, units: &[Combatant], side: Side) {
        let slot = side_slot(side);
        let mut group: Vec<usize> = Vec::new();
        let mut min = u32::MAX;
        for (i, unit) in units.iter().enumerate() {
            if unit.side != side || !unit.is_active() {
                continue;
            }
            if unit.hp < min {
                min = unit.hp;
                group.clear();
            }
            if unit.hp == min {
                group.push(i);
            }
        }
        self.lowest[slot] = group;
        self.lowest_hp[slot] = min;
    }

    /// 점이 속한 칸 (격자 밖이면 가장자리 칸).
    fn cell_of(&self, p: Vec2) -> (usize, usize) {
        let clamp = |v: f64, n: usize| ((v / self.cell).max(0.0) as usize).min(n - 1);
        (
            clamp(p.x - self.origin.x, self.cols),
            clamp(p.y - self.origin.y, self.rows),
        )
    }

    fn slot_of(&self, p: Vec2) -> usize {
        let (x, y) = self.cell_of(p);
        y * self.cols + x
    }
}

fn side_slot(side: Side) -> usize {
    match side {
        Side::Allied => 0,
        Side::Hostile => 1,
    }
}

/// 후보 `i` 가 전투에 남았고 지금까지의 최선보다 가까우면 (같으면 인덱스가 앞설 때) 갈아 끼운다.
fn consider(units: &[Combatant], i: usize, anchor: Vec2, best: &mut Option<(usize, f64)>) {
    let unit = &units[i];
    if !unit.is_active() {
        return;
    }
    let d = anchor.distance(unit.position);
    let better = best.is_none_or(|(b, bd)| d < bd || (d == bd && i < b));
    if better {
        *best = Some((i, d));
    }
}

/// `(cx, cy)` 를 중심으로 체비쇼프 거리가 `ring` 인 격자 안 칸을 모두 훑는다.
fn for_ring(
    cx: usize,
    cy: usize,
    ring: usize,
    cols: usize,
    rows: usize,
    mut visit: impl FnMut(usize, usize),
) {
    if ring == 0 {
        visit(cx, cy);
        return;
    }
    let (x0, x1) = (cx as isize - ring as isize, cx as isize + ring as isize);
    let (y0, y1) = (cy as isize - ring as isize, cy as isize + ring as isize);
    let inside =
        |x: isize, y: isize| x >= 0 && y >= 0 && (x as usize) < cols && (y as usize) < rows;
    for x in x0..=x1 {
        for y in [y0, y1] {
            if inside(x, y) {
                visit(x as usize, y as usize);
            }
        }
    }
    for y in (y0 + 1)..y1 {
        for x in [x0, x1] {
            if inside(x, y) {
                visit(x as usize, y as usize);
            }
        }
    }
}
