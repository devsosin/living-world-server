//! 전투 성능 벤치마크. 엔진이 한 틱마다 하는 일(`step` → 프레임 변환 → 행동 후보 → JSON 직렬화)을 단계별로 재고,
//! 틱 시간(p50/p99/max)·총 전투 시간·틱당 이벤트 수·틱당 페이로드 바이트를 출력한다.
//!
//! 사용: `cargo run --release -p battle-bench -- [시나리오...]` (기본: 12v20 200v200 1000v1000).
//! 시나리오는 `AvB` 꼴이다. 시드·스탯은 고정이라 같은 코드면 같은 전투가 나온다 (시간만 기계마다 다르다).

mod report;
mod scenario;

use std::env::args;
use std::process::ExitCode;
use std::time::Instant;

use living_world_protocol::{BattleFrame, BattleMessage};
use living_world_rules::actions::battle_options;
use living_world_rules::battle::{BattleState, UnitFrame, start_battle, step};

use report::{Report, Samples};
use scenario::{Scenario, build, parse};

/// 인자가 없을 때 돌리는 시나리오.
const DEFAULT_SCENARIOS: [&str; 3] = ["12v20", "200v200", "1000v1000"];

fn main() -> ExitCode {
    let args: Vec<String> = args().skip(1).collect();
    let names: Vec<String> = if args.is_empty() {
        DEFAULT_SCENARIOS.map(str::to_owned).to_vec()
    } else {
        args
    };
    for name in names {
        let Some(scenario) = parse(&name) else {
            eprintln!("시나리오 형식이 아니다: {name} (예: 1000v1000)");
            return ExitCode::FAILURE;
        };
        run(&scenario).print();
    }
    ExitCode::SUCCESS
}

fn run(scenario: &Scenario) -> Report {
    let Ok(mut state) = start_battle(build(scenario)) else {
        return Report::failed(scenario);
    };
    scenario::spread(&mut state, scenario);
    let mut samples = Samples::default();
    let mut previous: Option<Vec<UnitFrame>> = None;
    let started = Instant::now();
    while !state.is_finished() {
        previous = Some(tick(&mut state, previous.as_deref(), &mut samples));
    }
    samples.finish(scenario, &state, started.elapsed())
}

/// 한 틱: 단계별 시간을 `samples` 에 담고, 다음 틱의 `previous` 로 쓸 유닛 프레임을 돌려준다.
fn tick(
    state: &mut BattleState,
    previous: Option<&[UnitFrame]>,
    samples: &mut Samples,
) -> Vec<UnitFrame> {
    let t0 = Instant::now();
    let Ok(result) = step(state, &[]) else {
        return Vec::new();
    };
    let t1 = Instant::now();
    let battle_id = state.battle_id;
    let frame = BattleFrame::from_tick(battle_id, &result, previous);
    let t2 = Instant::now();
    let frame = frame.with_available_actions(&battle_options(state));
    let t3 = Instant::now();
    let bytes = serde_json::to_vec(&BattleMessage::BattleFrame(frame))
        .map(|json| json.len())
        .unwrap_or(0);
    let t4 = Instant::now();
    samples.push(
        [t1 - t0, t2 - t1, t3 - t2, t4 - t3],
        result.events.len(),
        bytes,
    );
    result.units
}
