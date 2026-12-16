//! 측정값 모음과 출력.

use std::time::Duration;

use living_world_rules::battle::BattleState;

use super::scenario::Scenario;

/// 틱 한 번의 단계: 규칙 진행, 프레임 변환, 행동 후보, 직렬화, (엔진 경로 밖) 델타 변환.
pub const STAGES: [&str; 5] = ["step", "frame", "options", "json", "delta"];

/// 엔진이 지금 보내는 합계(`battle_frame` + 행동 후보)까지만 틱 시간에 넣는다 (델타 변환은 제외).
const ENGINE_STAGES: usize = 4;

/// 한 틱의 JSON 바이트: 지금 보내는 프레임(행동 후보 포함), 행동 후보 없는 프레임, 컴팩트 델타.
#[derive(Clone, Copy)]
pub struct Sizes {
    pub total: usize,
    pub frame_only: usize,
    pub delta: usize,
}

/// 틱마다 쌓는 측정값.
#[derive(Default)]
pub struct Samples {
    stages: [Vec<Duration>; 5],
    events: Vec<usize>,
    sizes: [Vec<usize>; 3],
}

impl Samples {
    pub fn push(&mut self, stages: [Duration; 5], events: usize, sizes: Sizes) {
        for (list, value) in self.stages.iter_mut().zip(stages) {
            list.push(value);
        }
        self.events.push(events);
        for (list, value) in self
            .sizes
            .iter_mut()
            .zip([sizes.total, sizes.frame_only, sizes.delta])
        {
            list.push(value);
        }
    }

    pub fn finish(self, scenario: &Scenario, state: &BattleState, total: Duration) -> Report {
        let ticks = self.events.len();
        let mut whole: Vec<Duration> = (0..ticks)
            .map(|i| self.stages[..ENGINE_STAGES].iter().map(|s| s[i]).sum())
            .collect();
        whole.sort();
        let stage_p99 = self.stages.map(|mut list| {
            list.sort();
            percentile(&list, 99)
        });
        Report {
            name: scenario.name.clone(),
            ticks,
            total,
            p50: percentile(&whole, 50),
            p99: percentile(&whole, 99),
            max: whole.last().copied().unwrap_or_default(),
            stage_p99,
            events_per_tick: mean(&self.events),
            bytes_mean: self.sizes.clone().map(|list| mean(&list)),
            bytes_max: self.sizes.map(|list| list.into_iter().max().unwrap_or(0)),
            alive: state.units.iter().filter(|u| u.is_active()).count(),
            failed: false,
        }
    }
}

fn percentile(sorted: &[Duration], pct: usize) -> Duration {
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    sorted[((sorted.len() - 1) * pct).div_ceil(100)]
}

fn mean(values: &[usize]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().sum::<usize>() as f64 / values.len() as f64
}

/// 한 시나리오의 결과.
pub struct Report {
    name: String,
    ticks: usize,
    total: Duration,
    p50: Duration,
    p99: Duration,
    max: Duration,
    stage_p99: [Duration; 5],
    events_per_tick: f64,
    bytes_mean: [f64; 3],
    bytes_max: [usize; 3],
    alive: usize,
    failed: bool,
}

impl Report {
    pub fn failed(scenario: &Scenario) -> Report {
        Report {
            name: scenario.name.clone(),
            ticks: 0,
            total: Duration::ZERO,
            p50: Duration::ZERO,
            p99: Duration::ZERO,
            max: Duration::ZERO,
            stage_p99: [Duration::ZERO; 5],
            events_per_tick: 0.0,
            bytes_mean: [0.0; 3],
            bytes_max: [0; 3],
            alive: 0,
            failed: true,
        }
    }

    pub fn print(&self) {
        if self.failed {
            println!("{}: 전투를 시작하지 못했다", self.name);
            return;
        }
        println!("== {} ==", self.name);
        println!(
            "ticks={} total={} alive_at_end={}",
            self.ticks,
            ms(self.total),
            self.alive
        );
        println!(
            "tick(step+frame+options+json): p50={} p99={} max={}",
            ms(self.p50),
            ms(self.p99),
            ms(self.max)
        );
        let stages: Vec<String> = STAGES
            .iter()
            .zip(self.stage_p99)
            .map(|(name, p99)| format!("{name}={}", ms(p99)))
            .collect();
        println!("stage p99: {}", stages.join(" "));
        println!("events/tick={:.1}", self.events_per_tick);
        for ((name, mean), max) in ["payload(frame+actions)", "frame only", "delta"]
            .iter()
            .zip(self.bytes_mean)
            .zip(self.bytes_max)
        {
            println!("{name}/tick={mean:.0}B (max {max}B)");
        }
    }
}

fn ms(value: Duration) -> String {
    format!("{:.2}ms", value.as_secs_f64() * 1000.0)
}
