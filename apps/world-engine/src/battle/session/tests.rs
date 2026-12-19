//! 큰 전투의 틱 처리 시간 (D-053): `Session::advance` 는 규칙 한 틱 + 프레임·행동 후보 만들기다.
//! 표 출력: `cargo test -p world-engine --release session_advance -- --ignored --nocapture`.

use std::time::{Duration, Instant};

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::unit::Tactic;
use living_world_rules::battle::{
    BattleId, BattleParticipant, BattleSetup, Bounty, Side, start_battle,
};

use super::state::Session;

fn unit(id: u64, side: Side, player: bool, hp: u32, attack: u32) -> BattleParticipant {
    let stats = Attributes {
        max_hp: hp,
        max_mp: 30,
        attack,
        defense: 2,
        accuracy: 10,
        evasion: 0,
    };
    BattleParticipant {
        id: EntityId(id),
        side,
        is_player_character: player,
        stats,
        hp: stats.max_hp,
        mp: stats.max_mp,
        tactic: Tactic::default(),
        tame: None,
        taming_skill: 0,
        bounty: Bounty::default(),
    }
}

fn crowd(allied: u64, hostile: u64, seed: u64) -> BattleSetup {
    let mut parts = vec![unit(1, Side::Allied, true, 120, 12)];
    parts.extend((1..allied).map(|i| unit(10 + i, Side::Allied, false, 60, 9)));
    parts.extend((0..hostile).map(|i| unit(100 + i, Side::Hostile, false, 40, 9)));
    BattleSetup::new(BattleId(1), seed, parts)
}

#[test]
#[ignore = "성능 측정용"]
fn print_session_advance_time() {
    for (allied, hostile) in [(1, 1), (6, 6), (12, 12), (12, 20)] {
        let (mut total, mut worst, mut ticks, mut bytes) =
            (Duration::ZERO, Duration::ZERO, 0u32, 0usize);
        let (mut unit_bytes, mut event_bytes, mut action_bytes, mut action_count) =
            (0usize, 0usize, 0usize, 0usize);
        for seed in 0..20 {
            let mut session = Session::new(start_battle(crowd(allied, hostile, seed)).unwrap());
            loop {
                let at = Instant::now();
                let advance = session.advance().unwrap();
                let spent = at.elapsed();
                total += spent;
                worst = worst.max(spent);
                ticks += 1;
                bytes += serde_json::to_vec(&advance.frame).unwrap().len();
                unit_bytes += serde_json::to_vec(&advance.frame.units).unwrap().len();
                event_bytes += serde_json::to_vec(&advance.frame.events).unwrap().len();
                let options = session.frame_for(&advance.frame, 1).available_actions;
                let actions = serde_json::to_vec(&options).unwrap();
                action_bytes += actions.len();
                action_count += options.len();
                if advance.end.is_some() {
                    break;
                }
            }
        }
        println!(
            "{allied}v{hostile}: 평균 {:.1}µs / 최대 {:.1}µs, 프레임 JSON 평균 {} B (틱 {ticks}개)",
            total.as_secs_f64() * 1e6 / f64::from(ticks),
            worst.as_secs_f64() * 1e6,
            bytes / ticks as usize
        );
        let n = ticks as usize;
        println!(
            "    구성: 유닛 {} B + 이벤트 {} B + 행동 후보 {} B ({} 개) / 틱 · 전투 1회 평균 {} B",
            unit_bytes / n,
            event_bytes / n,
            action_bytes / n,
            action_count / n,
            bytes / 20
        );
    }
}
