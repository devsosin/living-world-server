//! 전투 성능 벤치마크. 엔진이 한 틱마다 하는 일(`step` → 프레임 변환 → 행동 후보 → JSON 직렬화)을 단계별로 재고,
//! 틱 시간(p50/p99/max)·총 전투 시간·틱당 이벤트 수·틱당 페이로드 바이트를 출력한다.
//! 컴팩트 델타(`battle_delta`)를 만드는 시간과 크기도 따로 잰다 (엔진 경로 밖, 비교용).
//!
//! 사용: `cargo run --release -p battle-bench -- [시나리오...]` (기본: 12v20 200v200 1000v1000).
//! 시나리오는 `AvB` 꼴이다. 시드·스탯은 고정이라 같은 코드면 같은 전투가 나온다 (시간만 기계마다 다르다).

mod report;
mod scenario;

use std::env::args;
use std::process::ExitCode;
use std::time::Instant;

use living_world_protocol::{
    BattleDelta, BattleFrame, BattleMessage, BattleSnapshot, Recorder, UnitSlots,
};
use living_world_rules::actions::battle_options;
use living_world_rules::battle::{BattleState, UnitFrame, start_battle, step};

use report::{Report, Samples, Sizes};
use scenario::{Scenario, build, parse};

/// 인자가 없을 때 돌리는 시나리오.
const DEFAULT_SCENARIOS: [&str; 3] = ["12v20", "200v200", "1000v1000"];

/// 직전 틱에서 이어받는 것.
struct Previous {
    units: Vec<UnitFrame>,
    frame: BattleFrame,
}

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
        record_size(&scenario);
    }
    ExitCode::SUCCESS
}

fn run(scenario: &Scenario) -> Report {
    let Ok(mut state) = start_battle(build(scenario)) else {
        return Report::failed(scenario);
    };
    scenario::spread(&mut state, scenario);
    let slots = UnitSlots::new(state.units.iter().map(|u| u.id));
    let mut samples = Samples::default();
    let mut previous: Option<Previous> = None;
    let started = Instant::now();
    while !state.is_finished() {
        previous = tick(&mut state, previous, &slots, &mut samples);
    }
    samples.finish(scenario, &state, started.elapsed())
}

/// 다시 보기 기록(SRV-151)의 크기와 틱당 기록 비용을 잰다: 같은 전투를 `Recorder` 로 다시 돌려 JSON·zstd 크기를 낸다.
fn record_size(scenario: &Scenario) {
    let Ok(mut state) = start_battle(build(scenario)) else {
        return;
    };
    scenario::spread(&mut state, scenario);
    let mut recorder = Recorder::new(&BattleSnapshot::from(&state));
    let mut previous: Option<Vec<UnitFrame>> = None;
    let mut push_times = Vec::new();
    while !state.is_finished() {
        let Ok(result) = step(&mut state, &[]) else {
            return;
        };
        let frame = BattleFrame::from_tick(state.battle_id, &result, previous.as_deref());
        let started = Instant::now();
        recorder.push(&frame);
        push_times.push(started.elapsed());
        previous = Some(result.units);
    }
    let replay = recorder.finish();
    let started = Instant::now();
    let json = serde_json::to_vec(&replay).unwrap_or_default();
    let packed = zstd::encode_all(&json[..], 3).unwrap_or_default();
    let encode = started.elapsed();
    push_times.sort();
    let at = |p: usize| {
        push_times
            .get(push_times.len().saturating_sub(1) * p / 100)
            .copied()
            .unwrap_or_default()
    };
    println!(
        "  다시 보기 기록: 틱 {} · JSON {} KB · zstd {} KB · 인코딩 {} ms · 틱당 기록 p50 {} µs p99 {} µs max {} µs",
        replay.deltas.len(),
        json.len() / 1024,
        packed.len() / 1024,
        encode.as_millis(),
        at(50).as_micros(),
        at(99).as_micros(),
        at(100).as_micros(),
    );
}

/// 한 틱: 단계별 시간을 `samples` 에 담고, 다음 틱이 이어받을 것을 돌려준다.
fn tick(
    state: &mut BattleState,
    previous: Option<Previous>,
    slots: &UnitSlots,
    samples: &mut Samples,
) -> Option<Previous> {
    let t0 = Instant::now();
    let result = step(state, &[]).ok()?;
    let t1 = Instant::now();
    let battle_id = state.battle_id;
    let frame = BattleFrame::from_tick(
        battle_id,
        &result,
        previous.as_ref().map(|p| p.units.as_slice()),
    );
    let t2 = Instant::now();
    let with_actions = frame.clone().with_available_actions(&battle_options(state));
    let t3 = Instant::now();
    let json_len = |message: &BattleMessage| serde_json::to_vec(message).map_or(0, |v| v.len());
    let total_bytes = json_len(&BattleMessage::BattleFrame(with_actions));
    let t4 = Instant::now();
    let delta = BattleDelta::between(previous.as_ref().map(|p| &p.frame), &frame, slots);
    let t5 = Instant::now();
    let delta_bytes = json_len(&BattleMessage::BattleDelta(delta));
    let units_bytes = json_len(&BattleMessage::BattleFrame(frame.clone()));
    samples.push(
        [t1 - t0, t2 - t1, t3 - t2, t4 - t3, t5 - t4],
        result.events.len(),
        Sizes {
            total: total_bytes,
            frame_only: units_bytes,
            delta: delta_bytes,
        },
    );
    Some(Previous {
        units: result.units,
        frame,
    })
}
