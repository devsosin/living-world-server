//! 균일 격자 위 8방향 A*. 같은 입력이면 같은 칸 목록 (동점은 칸 번호 순).

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::f64::consts::SQRT_2;

use super::constants::SECONDS_PER_HOUR;
use super::field::Field;

/// 8방향 이웃 (고정 순서 = 결정성).
const DIRECTIONS: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

type Cell = (u32, u32);

/// 우선순위 큐 항목: 작은 `f` 가 먼저, 동점이면 작은 칸 번호.
struct Open {
    f: f64,
    index: usize,
}

impl PartialEq for Open {
    fn eq(&self, other: &Open) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Open {}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Open) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Open {
    fn cmp(&self, other: &Open) -> Ordering {
        other
            .f
            .total_cmp(&self.f)
            .then_with(|| other.index.cmp(&self.index))
    }
}

/// `start` 칸에서 `goal` 칸까지 비용(초)이 가장 작은 칸 목록 (양 끝 포함). 도달 불가면 `None`.
pub(super) fn find_cells(field: &Field<'_>, start: Cell, goal: Cell) -> Option<Vec<Cell>> {
    let size = field.size();
    let total = (size * size) as usize;
    let index_of = |(cx, cy): Cell| (cy * size + cx) as usize;
    let heuristic = |cell: Cell| octile(cell, goal) / field.max_speed_kmh() * SECONDS_PER_HOUR;

    let mut cost = vec![f64::INFINITY; total];
    let mut parent: Vec<Option<usize>> = vec![None; total];
    let mut closed = vec![false; total];
    let mut open = BinaryHeap::new();
    cost[index_of(start)] = 0.0;
    open.push(Open {
        f: heuristic(start),
        index: index_of(start),
    });

    while let Some(Open { index, .. }) = open.pop() {
        if closed[index] {
            continue;
        }
        closed[index] = true;
        let current = ((index as u32) % size, (index as u32) / size);
        if current == goal {
            return Some(unwind(&parent, index, size));
        }
        for (dx, dy) in DIRECTIONS {
            let Some(next) = step(field, current, dx, dy) else {
                continue;
            };
            let next_index = index_of(next);
            let walk = step_seconds(field, current, next);
            let Some(walk) = walk else { continue };
            let new_cost = cost[index] + walk;
            if new_cost < cost[next_index] {
                cost[next_index] = new_cost;
                parent[next_index] = Some(index);
                open.push(Open {
                    f: new_cost + heuristic(next),
                    index: next_index,
                });
            }
        }
    }
    None
}

/// 이웃 칸. 격자 밖이거나 통행 불가, 대각선이 막힌 모서리를 가로지르면 `None`.
fn step(field: &Field<'_>, (cx, cy): Cell, dx: i32, dy: i32) -> Option<Cell> {
    let size = i64::from(field.size());
    let nx = i64::from(cx) + i64::from(dx);
    let ny = i64::from(cy) + i64::from(dy);
    if !(0..size).contains(&nx) || !(0..size).contains(&ny) {
        return None;
    }
    let (nx, ny) = (nx as u32, ny as u32);
    field.speed_kmh(nx, ny)?;
    if dx != 0 && dy != 0 {
        field.speed_kmh(nx, cy)?;
        field.speed_kmh(cx, ny)?;
    }
    Some((nx, ny))
}

/// 두 인접 칸 중심 사이 이동 초: 거리 ÷ 두 칸 속도의 조화 평균.
fn step_seconds(field: &Field<'_>, from: Cell, to: Cell) -> Option<f64> {
    let dx = f64::from(from.0.abs_diff(to.0));
    let dy = f64::from(from.1.abs_diff(to.1));
    let distance = dx.hypot(dy);
    let hours = distance
        * 0.5
        * (1.0 / field.speed_kmh(from.0, from.1)? + 1.0 / field.speed_kmh(to.0, to.1)?);
    Some(hours * SECONDS_PER_HOUR)
}

/// 옥타일 거리 (칸 단위, 8방향 최단 거리).
fn octile(a: Cell, b: Cell) -> f64 {
    let dx = f64::from(a.0.abs_diff(b.0));
    let dy = f64::from(a.1.abs_diff(b.1));
    dx.max(dy) + (SQRT_2 - 1.0) * dx.min(dy)
}

fn unwind(parent: &[Option<usize>], goal: usize, size: u32) -> Vec<Cell> {
    let mut cells = vec![];
    let mut at = Some(goal);
    while let Some(index) = at {
        cells.push(((index as u32) % size, (index as u32) / size));
        at = parent[index];
    }
    cells.reverse();
    cells
}
