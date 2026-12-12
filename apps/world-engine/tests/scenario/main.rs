//! 시나리오 시험: 고정 시드 + 가짜 시계로 한 판을 끝까지 재현한다.
//! 부대 0명 솔로로 시작 → 이동 → 조우 → 입력 없는 자동 전투 → 다음 조우에서 스킬·테이밍 → 편입 →
//! 부대 유닛이 함께 싸우는 세 번째 전투. 같은 시드로 다시 돌리면 이벤트 열·프레임 열이 같아야 한다.
#![allow(clippy::unwrap_used)]

mod play;

use serde_json::{Value, json};
use tokio::runtime::Builder;

use play::{BATTLE_REAL_MS, Play};

const SEED: u64 = 7;

/// 한 판을 끝까지 돌리고 (이벤트 열, 프레임 열, 마지막 스냅샷 요약) 을 돌려준다.
async fn play(seed: u64) -> (Vec<Value>, Vec<Value>, Value) {
    let mut play = Play::new(seed).await;
    let start = play.snapshot().await;
    assert_eq!(start["army"]["units"], json!([]), "솔로로 시작한다");

    // 첫 조우: 입력 없이 자동으로 끝난다. 전투 시간은 게임 시각을 먹지 않는다.
    play.walk_into_battle().await;
    let during = play.snapshot().await["clock"]["game_time_seconds"].clone();
    // 전투 한 판 분량(30초)의 실제 시간이 지나도 월드 시계는 서 있다.
    play.time.advance_ms(BATTLE_REAL_MS);
    play.finish_battle().await;
    let after = play.snapshot().await;
    assert_eq!(
        after["clock"]["game_time_seconds"], during,
        "전투 전후 게임 시각 동일"
    );
    assert_eq!(
        play.last("battle_ended")["payload"]["result"]["type"],
        "victory"
    );
    assert!(
        after["character"]["exp"].as_u64() > start["character"]["exp"].as_u64(),
        "{} / {}",
        play.last("battle_ended"),
        after["character"]
    );
    assert!(after["encounter"].is_null());

    // 둘째 조우: 스킬 → 다가가기 → 테이밍. 빈 부대에 자동 편입된다.
    play.walk_into_battle().await;
    play.fight_and_tame().await;
    let ended = play.last("battle_ended");
    let tries = play
        .frame_log
        .iter()
        .flat_map(|f| f["events"].as_array().cloned().unwrap_or_default())
        .filter(|e| e["type"] == "tame_attempted")
        .count();
    assert_eq!(
        ended["payload"]["tamed"].as_array().map(Vec::len),
        Some(1),
        "{ended} tries={tries}"
    );
    assert_eq!(play.count("unit_enlisted"), 1);
    let tamed = play.snapshot().await;
    assert_eq!(tamed["army"]["units"].as_array().unwrap().len(), 1);
    let friend = tamed["army"]["units"][0]["id"].clone();

    // 셋째 조우: 부대 유닛이 함께 싸운다.
    play.walk_into_battle().await;
    let units = play.last("battle_started")["payload"]["units"].clone();
    let allied: Vec<&Value> = units
        .as_array()
        .unwrap()
        .iter()
        .filter(|u| u["side"] == "allied")
        .collect();
    assert_eq!(allied.len(), 2, "플레이어 + 부대 유닛");
    assert!(allied.iter().any(|u| u["id"] == friend));
    play.finish_battle().await;
    let record = play.last("battle_ended")["payload"]["unit_records"].clone();
    assert!(record.as_array().unwrap().iter().any(|r| r["id"] == friend));

    let end = play.snapshot().await;
    let summary = json!({
        "character": end["character"], "army": end["army"], "pending": end["pending_tamed"],
        "state_version": end["state_version"], "seq": end["seq"], "clock": end["clock"]["game_time_seconds"],
    });
    (play.event_log, play.frame_log, summary)
}

/// 한 판을 자기 런타임(가짜 시간)에서 돌린다. 런타임마다 시계 눈금의 기준이 같아 반올림이 어긋나지 않는다.
fn replay(seed: u64) -> (Vec<Value>, Vec<Value>, Value) {
    Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(play(seed))
}

#[test]
fn the_whole_game_replays_identically_from_the_same_seed() {
    let first = replay(SEED);
    let second = replay(SEED);
    assert!(
        first.0.len() > 10 && first.1.len() > 50,
        "{} {}",
        first.0.len(),
        first.1.len()
    );
    assert_eq!(first.0, second.0, "이벤트 열");
    if let Some(at) = first.1.iter().zip(&second.1).position(|(a, b)| a != b) {
        panic!(
            "프레임 {at} 부터 다르다 ({} / {}): {} <> {}",
            first.1.len(),
            second.1.len(),
            first.1[at],
            second.1[at]
        );
    }
    assert_eq!(first.1, second.1, "프레임 열");
    assert_eq!(first.2, second.2, "마지막 상태");
}
