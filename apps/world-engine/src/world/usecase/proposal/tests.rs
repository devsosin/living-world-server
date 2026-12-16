use living_world_domain::ids::FactionId;
use living_world_domain::time::GameTime;
use living_world_protocol::{AiLayer, ProposalBody, ProposalEnvelope, StateVersion};
use living_world_rules::chief::{ChiefAction, SupplyKind};

use super::*;
use crate::world::repository::builtin_state;

fn envelope(id: &str, proposer: &str, version: u64, action: ChiefAction) -> ProposalEnvelope {
    ProposalEnvelope {
        proposal_id: id.into(),
        layer: AiLayer::Chief,
        proposer: proposer.into(),
        based_on_version: version,
        body: ProposalBody::Chief { action },
    }
}

fn orc(state: &WorldState) -> String {
    state.politics.factions[0].id.0.clone()
}

/// 첫 세력의 AI Chief 를 켠다 (D-107: 기본은 꺼짐).
fn enable_ai(state: &mut WorldState) {
    let id = state.politics.factions[0].id.clone();
    state.politics.ai_chief.push(id);
}

fn fingerprint(state: &WorldState) -> String {
    format!(
        "{:?}|{:?}|{:?}",
        state.state_version, state.politics.factions, state.politics.territories
    )
}

#[test]
fn a_valid_proposal_is_decided_but_never_changes_state_by_itself() {
    let mut state = builtin_state().unwrap();
    enable_ai(&mut state);
    let before = fingerprint(&state);
    let version = state.state_version.0;
    let me = orc(&state);
    let record = evaluate_in(
        &mut state,
        &envelope("p1", &me, version, ChiefAction::Wait),
        GameTime(0),
    );
    assert!(record.accepted);
    assert_eq!(fingerprint(&state), before, "검증은 상태를 바꾸지 않는다");
    assert_eq!(state.proposals.recent().count(), 1);
}

#[test]
fn violating_stale_and_duplicate_proposals_are_rejected_and_recorded() {
    let mut state = builtin_state().unwrap();
    enable_ai(&mut state);
    state.state_version = StateVersion(200);
    let before = fingerprint(&state);
    let version = state.state_version.0;
    let me = orc(&state);
    let attack = ChiefAction::Attack {
        target: FactionId("no_such_faction".into()),
    };
    let violating = evaluate_in(
        &mut state,
        &envelope("a", &me, version, attack),
        GameTime(0),
    );
    assert_eq!(violating.reject_reason.as_deref(), Some("unknown_faction"));
    let stale = evaluate_in(
        &mut state,
        &envelope("b", &me, 100, ChiefAction::Wait),
        GameTime(0),
    );
    let ok = evaluate_in(
        &mut state,
        &envelope("c", &me, version, ChiefAction::Wait),
        GameTime(0),
    );
    let again = evaluate_in(
        &mut state,
        &envelope("c", &me, version, ChiefAction::Wait),
        GameTime(0),
    );
    assert!(ok.accepted);
    assert_eq!(again.reject_reason.as_deref(), Some("duplicate"));
    assert_eq!(stale.reject_reason.as_deref(), Some("stale_version"));
    assert_eq!(fingerprint(&state), before);
    assert_eq!(state.proposals.recent().count(), 4);
}

#[test]
fn rejections_count_as_fallbacks_in_the_ai_status() {
    let mut state = builtin_state().unwrap();
    let version = state.state_version.0;
    evaluate_in(
        &mut state,
        &envelope("x", "ghost", version, ChiefAction::Wait),
        GameTime(0),
    );
    let status = state.ai.status();
    assert_eq!(status.by_layer[&AiLayer::Chief].fallbacks, 1);
}

#[test]
fn a_proposal_for_a_faction_without_ai_chief_is_rejected_as_not_enabled() {
    let mut state = builtin_state().unwrap();
    let version = state.state_version.0;
    let me = orc(&state);
    let record = evaluate_in(
        &mut state,
        &envelope("off", &me, version, ChiefAction::Wait),
        GameTime(0),
    );
    assert_eq!(record.reject_reason.as_deref(), Some("not_enabled"));
    assert!(state.politics.chief_plans.is_empty());
}

#[test]
fn a_passing_chief_proposal_is_kept_as_a_plan_and_a_newer_one_replaces_it() {
    let mut state = builtin_state().unwrap();
    enable_ai(&mut state);
    let version = state.state_version.0;
    let me = orc(&state);
    evaluate_in(
        &mut state,
        &envelope("a", &me, version, ChiefAction::Wait),
        GameTime(0),
    );
    evaluate_in(
        &mut state,
        &envelope(
            "b",
            &me,
            version,
            ChiefAction::Supply {
                kind: SupplyKind::Food,
            },
        ),
        GameTime(0),
    );
    assert_eq!(state.politics.chief_plans.len(), 1);
    assert!(matches!(
        state.politics.chief_plans[0].1,
        ChiefAction::Supply { .. }
    ));
}
