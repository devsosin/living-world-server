//! AI Chief (SRV-68, D-107): 켠 세력만 검증을 통과한 AI 계획을 쓰고, 없거나 거부되면 같은 틱에 정책이 정한다.

use living_world_domain::ids::FactionId;
use living_world_domain::time::GameTime;
use living_world_protocol::{AiLayer, DecisionSource};
use living_world_rules::chief::{ChiefAction, SupplyKind};

use super::*;
use crate::world::faction::TICK_SECONDS;

fn orcs() -> FactionId {
    FactionId::new("redfang_orcs")
}

fn resources(state: &WorldState) -> Vec<(String, u32, u32)> {
    state
        .politics
        .factions
        .iter()
        .map(|f| (f.id.0.clone(), f.resources.food, f.resources.troops))
        .collect()
}

#[test]
fn without_a_plan_an_ai_faction_gets_the_same_result_as_the_policy_in_the_same_tick() {
    let mut off = world();
    let mut on = world();
    on.politics.ai_chief.push(orcs());
    run_ticks(&mut off, 3);
    run_ticks(&mut on, 3);
    assert_eq!(
        resources(&off),
        resources(&on),
        "AI 가 없으면 정책 결과와 같다"
    );
    // 기록과 폴백 계측: 켠 세력만 `policy` 로 기록한다.
    let records: Vec<_> = on.proposals.recent().collect();
    assert_eq!(records.len(), 3);
    assert!(records.iter().all(|r| r.source == DecisionSource::Policy
        && !r.accepted
        && r.proposer == "redfang_orcs"));
    assert_eq!(on.ai.status().by_layer[&AiLayer::Chief].fallbacks, 3);
    assert_eq!(off.proposals.recent().count(), 0);
}

#[test]
fn a_passing_plan_is_used_once_instead_of_the_policy_and_changes_the_strategy() {
    let mut policy = world();
    let mut planned = world();
    planned.politics.ai_chief.push(orcs());
    // 정책이 고르지 않을 행동: 식량 보급(식량 +, 병력 -) 대신 가만히 있는다.
    planned.politics.set_plan(orcs(), ChiefAction::Wait);
    run_ticks(&mut policy, 1);
    run_ticks(&mut planned, 1);
    assert!(
        planned.politics.chief_plans.is_empty(),
        "계획은 한 번만 쓴다"
    );
    assert_ne!(
        resources(&policy),
        resources(&planned),
        "다른 전략이 나와야 한다"
    );
    // 규칙 위반 없음: 병력 상한과 자원 불변 조건은 그대로다.
    for faction in &planned.politics.factions {
        assert!(faction.resources.troops <= faction.troops_cap);
    }
    // 계획을 쓴 틱은 폴백이 아니다.
    assert_eq!(planned.ai.status().by_layer[&AiLayer::Chief].fallbacks, 0);
}

#[test]
fn a_plan_that_became_invalid_falls_back_to_the_policy_in_the_same_tick() {
    let mut state = world();
    state.politics.ai_chief.push(orcs());
    // 틱 시점에 식량을 댈 수 없게 된 공격 계획 (검증은 틱에서 한 번 더 한다).
    let target = state.politics.factions[1].id.clone();
    state
        .politics
        .set_plan(orcs(), ChiefAction::Attack { target });
    state
        .politics
        .faction_mut(&orcs())
        .unwrap()
        .resources
        .troops = 1;
    let mut reference = world();
    reference
        .politics
        .faction_mut(&orcs())
        .unwrap()
        .resources
        .troops = 1;
    run_ticks(&mut state, 1);
    run_ticks(&mut reference, 1);
    assert_eq!(resources(&state), resources(&reference));
    let record = state.proposals.recent().last().unwrap();
    assert_eq!(record.reject_reason.as_deref(), Some("commit_rejected"));
    assert_eq!(record.source, DecisionSource::Policy);
}

#[test]
fn a_plan_for_a_faction_that_is_not_flagged_is_ignored() {
    let mut state = world();
    state.politics.set_plan(
        orcs(),
        ChiefAction::Supply {
            kind: SupplyKind::Troops,
        },
    );
    let mut reference = world();
    run_ticks(&mut state, 1);
    run_ticks(&mut reference, 1);
    assert_eq!(resources(&state), resources(&reference));
}

/// 모의 LLM 이 낸 제안을 매 틱 검증·계획·확정하면, 같은 시작 상태에서 정책과 다른 전략이 나오되 규칙은 어기지 않는다.
#[tokio::test]
async fn mock_proposals_drive_a_different_strategy_without_breaking_the_rules() {
    use living_world_ai_client::{
        AiConfig, AiGateway, AiTelemetry, MockBehavior, MockLlm, chief_brief, chief_request,
    };
    use std::sync::Arc;

    use living_world_protocol::{AiMode, ProposalEnvelope};

    use crate::world::faction::chief_inputs;
    use crate::world::usecase::proposal::evaluate_in as evaluate_proposal_in;

    let config = AiConfig {
        mode: AiMode::Mock,
        ..AiConfig::default()
    };
    let gateway = AiGateway::new(
        Some(Arc::new(MockLlm::new(MockBehavior::Valid))),
        config.clone(),
        AiTelemetry::from_config(&config),
    );
    let mut ai = world();
    ai.politics.ai_chief.push(orcs());
    let mut policy = world();
    for n in 1..=6u64 {
        let own = ai.politics.faction(&orcs()).unwrap().clone();
        let (risk, blocked) = chief_inputs(&ai.politics, &ai.map.regions, &orcs());
        let brief = chief_brief(&own, &ai.politics.factions, risk, blocked);
        let body = gateway
            .propose(AiLayer::Chief, chief_request(&brief), n * 61_000)
            .await
            .unwrap();
        let envelope = ProposalEnvelope {
            proposal_id: format!("p{n}"),
            layer: AiLayer::Chief,
            proposer: orcs().0,
            based_on_version: ai.state_version.0,
            body,
        };
        evaluate_proposal_in(&mut ai, &envelope, GameTime(START + n * TICK_SECONDS));
        tick(&mut ai, GameTime(START + n * TICK_SECONDS));
        tick(&mut policy, GameTime(START + n * TICK_SECONDS));
        for faction in &ai.politics.factions {
            assert!(faction.resources.troops <= faction.troops_cap, "병력 상한");
        }
    }
    assert_ne!(resources(&ai), resources(&policy), "정책과 다른 전략");
    let used = ai
        .proposals
        .recent()
        .filter(|record| record.source == DecisionSource::Ai && record.accepted)
        .count();
    assert!(used >= 1, "검증을 통과한 AI 제안이 있어야 한다");
}
