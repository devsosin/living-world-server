//! 이동 수단이 중간에 바뀌는 이동의 시간표. 경로(`TravelPath`)는 처음 수단으로 한 번만 계산해 두고,
//! 수단이 바뀌면 지난 시간에 수단별 속도 비를 곱해 "경로 시간(work)" 으로 바꿔 위치를 찾는다.
//! 같은 입력은 같은 결과이고 전환 시각 앞뒤의 위치가 이어진다 (경로를 다시 찾지 않는다).

use living_world_domain::character::{BASE_STAMINA_MAX, Stamina};
use living_world_domain::time::GameTime;
use serde::{Deserialize, Serialize};

use super::errors::MoveError;
use super::pathing::{MovementMode, PathSample};
use super::travel::Travel;
use crate::stamina::{Pace, run_seconds_until_units_empty, stamina_over, stamina_units_over};

/// 이동 수단이 바뀐 지점: 출발 후 `at_seconds` 부터 `mode` 로 움직인다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeChange {
    pub at_seconds: u64,
    pub mode: MovementMode,
}

/// 같은 수단으로 움직인 한 구간: `[start, end)` 출발 후 초.
struct Period {
    start: u64,
    end: u64,
    mode: MovementMode,
}

impl Travel {
    /// `now` 에 쓰는 이동 수단.
    pub fn mode_at(&self, now: GameTime) -> MovementMode {
        self.mode_at_elapsed(now.seconds_since(self.departed_at))
    }

    /// `now` 의 스태미나: 출발 때 값에서 달린 구간은 줄이고 걸은 구간은 채워 다시 센다.
    pub fn stamina_at(&self, now: GameTime) -> Stamina {
        self.stamina_at_elapsed(now.seconds_since(self.departed_at))
    }

    /// `now` 까지 출발 뒤 걸은 시간과 달린 시간 (게임 초). 단련(걷기)·수련이 서버가 계산한 이동 시간으로만 오르게 한다.
    pub fn pace_seconds_at(&self, now: GameTime) -> (u64, u64) {
        let elapsed = now.seconds_since(self.departed_at);
        self.stamina_spans(elapsed)
            .into_iter()
            .fold((0, 0), |(walk, run), (pace, seconds)| match pace {
                Pace::Run => (walk, run + seconds),
                Pace::Walk | Pace::Idle => (walk + seconds, run),
            })
    }

    /// `now` 이후 처음 오는 이동 수단 전환 (시각, 새 수단). 스태미나 바닥 전환도 포함한다.
    /// 도착 뒤의 전환은 없는 것으로 친다.
    pub fn next_mode_switch(&self, now: GameTime) -> Option<(GameTime, MovementMode)> {
        let elapsed = now.seconds_since(self.departed_at);
        let total = self.total_seconds();
        self.mode_changes
            .iter()
            .find(|change| change.at_seconds > elapsed && change.at_seconds < total)
            .map(|change| {
                (
                    GameTime(self.departed_at.0 + change.at_seconds),
                    change.mode,
                )
            })
    }

    /// `now` 에 이동 수단을 `mode` 로 바꾼 이동 (이동 중 달리기 토글). 경로는 그대로이고 남은 구간의
    /// 속도·도착 시각만 다시 계산한다. 이미 정해 둔 `now` 이후의 자동 전환은 새로 계산한다.
    /// 스태미나가 0 이면 달리기를 요청해도 걷기로 남는다 (거절하지 않는다). 달리면 스태미나가 바닥나는
    /// 시각에 걷기로 돌아가는 전환을 함께 담는다.
    ///
    /// # Errors
    /// 도착 시각 이후면 `MoveError::AlreadyArrived`.
    pub fn with_mode(&self, now: GameTime, mode: MovementMode) -> Result<Travel, MoveError> {
        let elapsed = now.seconds_since(self.departed_at);
        if elapsed >= self.total_seconds() {
            return Err(MoveError::AlreadyArrived);
        }
        let mut next = self.clone();
        next.mode_changes
            .retain(|change| change.at_seconds < elapsed);
        let wanted = if mode == MovementMode::Run && next.stamina_at_elapsed(elapsed).is_empty() {
            MovementMode::Walk
        } else {
            mode
        };
        if next.mode_at_elapsed(elapsed) != wanted {
            next.mode_changes.push(ModeChange {
                at_seconds: elapsed,
                mode: wanted,
            });
        }
        next.plan_exhaustion(elapsed);
        Ok(next)
    }

    /// 처음 수단이 달리기인 이동에 스태미나 바닥 전환을 미리 담는다 (계획 직후 한 번).
    pub(super) fn with_exhaustion_planned(mut self) -> Travel {
        self.plan_exhaustion(0);
        self
    }

    /// 출발 후 `elapsed` 초에 달리는 중이면 스태미나가 바닥나는 시각에 걷기로 돌아가는 전환을 담는다.
    fn plan_exhaustion(&mut self, elapsed: u64) {
        if self.mode_at_elapsed(elapsed) != MovementMode::Run {
            return;
        }
        let at_seconds = elapsed
            + run_seconds_until_units_empty(
                self.stamina_units_at_elapsed(elapsed),
                self.run_drain_percent,
            );
        if at_seconds < self.total_seconds() {
            self.mode_changes.push(ModeChange {
                at_seconds,
                mode: MovementMode::Walk,
            });
        }
    }

    /// 출발 후 `elapsed` 초에 경로 위 지점.
    pub(super) fn sample_elapsed(&self, elapsed: u64) -> PathSample {
        let total = self.total_seconds();
        let mut sample = self.path.sample_work(self.work_at(elapsed));
        sample.elapsed_seconds = elapsed.min(total);
        if elapsed >= total {
            sample.arrived = true;
        }
        sample
    }

    /// 출발 후 `elapsed` 초까지 간 경로 시간 (경로의 첫 수단 속도로 잰 게임 초).
    pub(super) fn work_at(&self, elapsed: u64) -> f64 {
        self.periods()
            .iter()
            .take_while(|period| period.start < elapsed)
            .map(|period| (elapsed.min(period.end) - period.start) as f64 * self.rate(period.mode))
            .sum()
    }

    /// 걷기 속도로 잰 경로 위 진행 시간 (`StoppedOnRoute::traveled_seconds` 의 단위).
    pub(super) fn walk_seconds_at(&self, elapsed: u64) -> u64 {
        let walk_per_work = self.path.mode.profile().speed_multiplier
            / MovementMode::Walk.profile().speed_multiplier;
        (self.work_at(elapsed).min(self.path.total_seconds() as f64) * walk_per_work).round() as u64
    }

    pub(super) fn timeline_total_seconds(&self) -> u64 {
        let mut remaining = self.path.total_seconds() as f64;
        for period in self.periods() {
            let rate = self.rate(period.mode);
            let capacity = (period.end - period.start).min(u64::MAX / 2) as f64 * rate;
            if remaining <= capacity || period.end == u64::MAX {
                return (period.start as f64 + remaining / rate).round() as u64;
            }
            remaining -= capacity;
        }
        unreachable!("마지막 구간은 끝이 없다")
    }

    fn mode_at_elapsed(&self, elapsed: u64) -> MovementMode {
        self.periods()
            .iter()
            .rev()
            .find(|period| period.start <= elapsed)
            .map_or(self.path.mode, |period| period.mode)
    }

    fn stamina_at_elapsed(&self, elapsed: u64) -> Stamina {
        stamina_over(
            self.start_or_full(),
            self.stamina_spans(elapsed),
            self.run_drain_percent,
        )
    }

    /// 소수 부분까지 센 스태미나 (바닥나는 시각 계산용).
    fn stamina_units_at_elapsed(&self, elapsed: u64) -> u64 {
        stamina_units_over(
            self.start_or_full(),
            self.stamina_spans(elapsed),
            self.run_drain_percent,
        )
    }

    fn start_or_full(&self) -> Stamina {
        self.start_stamina
            .unwrap_or_else(|| Stamina::full(BASE_STAMINA_MAX))
    }

    fn stamina_spans(&self, elapsed: u64) -> Vec<(Pace, u64)> {
        self.periods()
            .iter()
            .take_while(|period| period.start < elapsed)
            .map(|period| (period.mode.pace(), elapsed.min(period.end) - period.start))
            .collect()
    }

    /// 경로 속도 대비 `mode` 의 속도 비.
    fn rate(&self, mode: MovementMode) -> f64 {
        mode.profile().speed_multiplier / self.path.mode.profile().speed_multiplier
    }

    fn periods(&self) -> Vec<Period> {
        let mut starts = vec![(0, self.path.mode)];
        starts.extend(
            self.mode_changes
                .iter()
                .map(|change| (change.at_seconds, change.mode)),
        );
        starts
            .iter()
            .enumerate()
            .map(|(index, &(start, mode))| Period {
                start,
                end: starts.get(index + 1).map_or(u64::MAX, |next| next.0),
                mode,
            })
            .collect()
    }
}
