//! 같은 시드와 같은 (틱, 입력) 열이면 같은 결과, 기록한 명령 로그로 규칙 재현이 같은 결과.

use living_world_protocol::{
    BattleActionRequest, BattleEndInfo, BattleId, BattleInput, IdempotencyKey,
};
use living_world_rules::battle::{constants::RULE_VERSION, replay_logged};

use super::fixture::{Captured, Rig, rig, setup};
use crate::battle::BattleReport;
use crate::battle::usecase::submit;
use crate::world::DEV_WORLD_ID;

async fn play(seed: u64) -> BattleReport {
    let rig: Rig = rig();
    let captured: Captured = rig.start_capturing(seed).await;
    for (after, key, input) in [
        (
            3,
            "a",
            BattleInput::UseSkill {
                skill_id: "guard".into(),
                target_id: None,
            },
        ),
        (20, "b", BattleInput::SetAuto),
    ] {
        rig.ticks(after).await;
        let request = BattleActionRequest {
            battle_id: BattleId(7),
            idempotency_key: IdempotencyKey(key.into()),
            input,
        };
        let store = rig.app.world(DEV_WORLD_ID).unwrap();
        // 규칙이 거절하는 입력은 이 시험의 관심이 아니다 (같은 거절이 두 번 일어나면 그것도 같은 열이다).
        let _ = submit(DEV_WORLD_ID, store, rig.app.battles(), request).await;
    }
    rig.ticks(160).await;
    let report = captured.lock().unwrap().clone();
    report.expect("전투가 끝나 훅이 불려야 한다")
}

#[tokio::test(start_paused = true)]
async fn same_seed_and_inputs_give_the_same_result() {
    let (first, second) = (play(9).await, play(9).await);
    assert_eq!(first.end, second.end);
    assert_eq!(first.state.command_log(), second.state.command_log());
    assert!(!first.state.command_log().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_recorded_log_replays_to_the_same_end_and_the_rule_version_is_kept() {
    let report = play(9).await;
    assert_eq!(report.state.rule_version(), RULE_VERSION);
    let (state, ticks) = replay_logged(setup(9), report.state.command_log()).unwrap();
    let last = ticks.last().unwrap();
    let replayed = BattleEndInfo::from_tick(state.battle_id, last, state.tamed()).unwrap();
    // 다시 돌린 결과에는 저장 여부(`replay_available`)가 없다: 나머지가 같으면 된다.
    let live = BattleEndInfo {
        replay_available: false,
        ..report.end.clone()
    };
    assert_eq!(replayed, live);
}
