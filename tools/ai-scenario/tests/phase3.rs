//! PHASE 3 시나리오 (SRV-169): 엔진 + scheduler-worker + ai-worker 를 이어 AI 계층 전체를 고배속(1000배)으로
//! `off`·`mock`·`replay`·장애·예산 초과 아래서 끝까지 돌린다. 시계는 가짜(시험은 실제 시간을 쓰지 않는다).
//!
//! 판정은 엔진이 저장한 이벤트 열(`events`)과 제안 장부(`/api/ai/proposals`)로만 한다: AI 는 제안만 하고
//! 확정은 엔진이 하므로, 어떤 AI 아래서도 사건은 끝까지 풀려야 하고 규칙을 어긴 제안은 확정되지 않는다.
#![allow(clippy::unwrap_used)]

mod support;

use std::path::PathBuf;
use std::{env, fs, process};

use living_world_ai_client::MockBehavior;
use llmapi::LlmError;
use serde_json::{Value, json};

use support::{Ai, Rig, Setup};

/// 오크 분쟁(식량난 → 정찰대 → 경비대 습격 → 국경 긴장 → 국경전)이 끝나고도 남는 게임 일수.
const DAYS: u64 = 8;

fn temp_dir(name: &str) -> PathBuf {
    let dir = env::temp_dir().join(format!("lw-scenario-{name}-{}", process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

async fn run(ai: Ai) -> Rig {
    let mut rig = Rig::start(Setup::new(ai)).await;
    rig.run_game_days(DAYS).await;
    rig
}

/// 사건이 끝까지 풀렸는가: 국경전 보고가 끝났고 닫힌 사건이 있다.
async fn assert_resolved(rig: &Rig) {
    let events = rig.events().await;
    let ended = events
        .iter()
        .filter(|e| e["kind"] == "war_report" && e["payload"]["status"] == "ended")
        .count();
    assert!(
        ended >= 1,
        "국경전이 끝나지 않았다: {:?}",
        rig.kinds().await
    );
    assert!(rig.count("world_event_resolved").await >= 1);
}

/// AI 가 입힌 서술이 하나도 없다 = 모든 서술이 서버 템플릿.
async fn assert_all_template(rig: &Rig) {
    for event in rig.events().await {
        assert_eq!(event["staging"]["source"], "template", "{event}");
    }
    assert_eq!(rig.count("staging_updated").await, 0);
}

/// 가장 단순한 비교용 서명: 이벤트 종류 열.
async fn signature(rig: &Rig) -> Vec<String> {
    rig.kinds().await
}

fn accepted(proposals: &[Value], layer: &str) -> usize {
    proposals
        .iter()
        .filter(|p| p["layer"] == layer && p["accepted"] == true && p["source"] == "ai")
        .count()
}

#[tokio::test(start_paused = true)]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
async fn with_ai_off_the_orc_dispute_resolves_on_templates_alone() {
    let rig = run(Ai::Off).await;
    assert_resolved(&rig).await;
    assert_all_template(&rig).await;
    assert!(
        rig.proposals()
            .await
            .iter()
            .all(|p| p["source"] == "policy")
    );
}

#[tokio::test(start_paused = true)]
async fn with_mock_ai_the_dispute_resolves_and_the_ai_layers_took_part() {
    let rig = run(Ai::Mock(MockBehavior::Valid)).await;
    assert_resolved(&rig).await;
    let proposals = rig.proposals().await;
    // World AI 가 사건을 열었고 Chief 가 계획을 냈고, 엔진이 채택했다.
    assert!(accepted(&proposals, "world") >= 1, "{proposals:?}");
    assert!(accepted(&proposals, "chief") >= 1, "{proposals:?}");
    // 연출 서술은 AI 가 늦게 입혔다.
    assert!(rig.count("staging_updated").await >= 1);
}

#[tokio::test(start_paused = true)]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
async fn the_same_seed_gives_the_same_world_and_ai_changes_the_course() {
    let first = run(Ai::Mock(MockBehavior::Valid)).await;
    let second = run(Ai::Mock(MockBehavior::Valid)).await;
    assert_eq!(
        first.events().await,
        second.events().await,
        "같은 시드·같은 AI 는 같은 판"
    );
    let off = run(Ai::Off).await;
    assert_ne!(
        signature(&first).await,
        signature(&off).await,
        "AI 제안이 사건 진행을 바꾼다"
    );
}

#[tokio::test(start_paused = true)]
async fn rule_breaking_proposals_are_rejected_and_the_game_still_resolves() {
    let rig = run(Ai::Mock(MockBehavior::Violating)).await;
    assert_resolved(&rig).await;
    let proposals = rig.proposals().await;
    assert!(!proposals.is_empty());
    assert!(
        proposals
            .iter()
            .all(|p| p["source"] == "policy" || p["accepted"] == false),
        "규칙을 어긴 제안이 채택됐다: {proposals:?}"
    );
}

#[tokio::test(start_paused = true)]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
async fn an_ai_outage_falls_back_to_the_templates_and_the_world_never_stalls() {
    let off = run(Ai::Off).await;
    for behavior in [
        MockBehavior::Fail(LlmError::Auth("down".into())),
        MockBehavior::Malformed,
    ] {
        let rig = run(Ai::Mock(behavior)).await;
        assert_resolved(&rig).await;
        assert_all_template(&rig).await;
        // 호출이 모두 실패하면 상태에 닿는 것이 없다: AI 가 꺼진 판과 이벤트 열이 같다.
        assert_eq!(signature(&rig).await, signature(&off).await);
    }
}

#[tokio::test(start_paused = true)]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
async fn a_replay_without_recordings_is_an_outage_too() {
    let off = run(Ai::Off).await;
    let rig = run(Ai::Replay(temp_dir("empty"))).await;
    assert_resolved(&rig).await;
    assert_eq!(signature(&rig).await, signature(&off).await);
}

#[tokio::test(start_paused = true)]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
async fn a_recorded_run_replays_identically_without_any_live_call() {
    let dir = temp_dir("snap");
    let recorded = run(Ai::Record(dir.clone())).await;
    let files = fs::read_dir(&dir).unwrap().count();
    assert!(files > 0, "스냅샷이 남지 않았다");
    let replayed = run(Ai::Replay(dir.clone())).await;
    assert_resolved(&replayed).await;
    assert_eq!(recorded.events().await, replayed.events().await);
    assert_eq!(recorded.proposals().await, replayed.proposals().await);
    assert_eq!(
        fs::read_dir(&dir).unwrap().count(),
        files,
        "재생은 새 스냅샷을 쓰지 않는다"
    );
    let _ = fs::remove_dir_all(dir);
}

#[tokio::test(start_paused = true)]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
async fn exhausting_the_budget_stops_the_calls_but_not_the_game() {
    let free = run(Ai::Mock(MockBehavior::Valid)).await;
    let mut setup = Setup::new(Ai::Mock(MockBehavior::Valid));
    setup.config.budget.total = 1;
    let mut capped = Rig::start(setup).await;
    capped.run_game_days(DAYS).await;
    assert_resolved(&capped).await;
    let calls = |rig: &Rig| -> u64 {
        let status = serde_json::to_value(rig.telemetry.status()).unwrap();
        ["world", "chief", "individual"]
            .iter()
            .map(|layer| status["by_layer"][layer]["calls"].as_u64().unwrap_or(0))
            .sum()
    };
    assert!(
        calls(&capped) < calls(&free) / 2,
        "{} / {}",
        calls(&capped),
        calls(&free)
    );
    let status = serde_json::to_value(capped.telemetry.status()).unwrap();
    assert!(
        status["by_layer"]["chief"]["fallbacks"].as_u64().unwrap() > 0,
        "{status}"
    );
}

#[tokio::test(start_paused = true)]
async fn at_three_thousand_times_speed_calls_stay_under_the_real_time_floors() {
    let mut setup = Setup::new(Ai::Mock(MockBehavior::Valid));
    setup.scale = 3_000.0;
    let mut rig = Rig::start(setup).await;
    let real_secs = 600;
    rig.run_real(real_secs).await;
    let status = serde_json::to_value(rig.telemetry.status()).unwrap();
    let calls = |layer: &str| status["by_layer"][layer]["calls"].as_u64().unwrap();
    // 하한은 실제 시간 기준이다 (Chief 60초, World 300초): 게임이 3000배로 달려도 호출은 그만큼 늘지 않는다.
    assert!(calls("chief") <= real_secs / 60 + 2, "{status}");
    assert!(calls("world") <= real_secs / 300 + 2, "{status}");
    // 서술은 새 사건 이벤트당 한 번이다.
    let events = rig.events().await.len() as u64;
    assert!(
        calls("individual") <= events,
        "{} / {events}",
        calls("individual")
    );
    assert!(
        rig.count("world_event_started").await >= 1,
        "고배속에서도 세계는 움직인다"
    );
}

#[tokio::test(start_paused = true)]
async fn an_npc_line_and_a_quest_offer_arrive_late_and_leave_the_facts_alone() {
    let mut rig = Rig::start(Setup::new(Ai::Mock(MockBehavior::Valid))).await;
    let (status, _) = rig
        .act(json!({"action_id": "talk_npc", "target_id": "gate_captain"}))
        .await;
    assert_eq!(status, 200);
    let line = rig.events().await.pop().unwrap();
    assert_eq!(line["kind"], "dialogue_line");
    assert_eq!(
        line["payload"]["line"]["source"], "template",
        "먼저 템플릿 대사가 나간다"
    );
    let template_text = line["text"].clone();
    let line_seq = line["seq"].as_u64().unwrap();
    let dialogue = line["payload"]["dialogue_id"].clone();
    // AI 가 늦게 입힌다: 새 이벤트(staging_updated)로 오고 원래 이벤트의 사실(text)은 그대로다.
    rig.run_real(15).await;
    let events = rig.events().await;
    let late = events
        .iter()
        .find(|e| e["kind"] == "staging_updated" && e["payload"]["event_seq"] == line_seq)
        .unwrap_or_else(|| panic!("대사에 서술이 입혀지지 않았다: {events:?}"));
    assert!(late["seq"].as_u64().unwrap() > line_seq);
    assert_eq!(late["payload"]["staging"]["source"], "ai");
    let original = events.iter().find(|e| e["seq"] == line_seq).unwrap();
    assert_eq!(original["text"], template_text);
    // 의뢰 제안: 질문하면 AI 가 정한 템플릿으로 의뢰가 나오고, 수락은 서버 표 그대로 기록된다.
    let (status, _) = rig
        .act(json!({"action_id": "dialogue_choose", "target_id": dialogue, "choice_id": "quest_ask"}))
        .await;
    assert_eq!(status, 200);
    let offer = rig
        .events()
        .await
        .into_iter()
        .rev()
        .find(|e| e["kind"] == "dialogue_line")
        .unwrap();
    let choices: Vec<&str> = offer["payload"]["choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["choice_id"].as_str().unwrap())
        .collect();
    assert_eq!(choices, ["quest_accept", "quest_decline"], "{offer}");
    let (status, _) = rig
        .act(json!({"action_id": "dialogue_choose", "target_id": dialogue, "choice_id": "quest_accept"}))
        .await;
    assert_eq!(status, 200);
    assert_eq!(rig.count("quest_accepted").await, 1);
}

#[tokio::test(start_paused = true)]
async fn npc_talk_with_ai_down_keeps_the_template_line_and_the_quest_still_works() {
    let mut rig = Rig::start(Setup::new(Ai::Mock(MockBehavior::Fail(LlmError::Auth(
        "down".into(),
    )))))
    .await;
    rig.act(json!({"action_id": "talk_npc", "target_id": "gate_captain"}))
        .await;
    rig.run_real(15).await;
    assert_eq!(rig.count("staging_updated").await, 0);
    let line = rig
        .events()
        .await
        .into_iter()
        .rev()
        .find(|e| e["kind"] == "dialogue_line")
        .unwrap();
    assert_eq!(line["payload"]["line"]["source"], "template");
    let dialogue = line["payload"]["dialogue_id"].clone();
    rig.act(
        json!({"action_id": "dialogue_choose", "target_id": dialogue, "choice_id": "quest_ask"}),
    )
    .await;
    rig.act(
        json!({"action_id": "dialogue_choose", "target_id": dialogue, "choice_id": "quest_accept"}),
    )
    .await;
    assert_eq!(
        rig.count("quest_accepted").await,
        1,
        "AI 없이도 첫 템플릿 의뢰가 나온다"
    );
}
