use living_world_domain::ids::FactionId;
use living_world_domain::time::GameTime;
use living_world_protocol::{AiLayer, ProposalBody, ProposalEnvelope, StateVersion};
use living_world_rules::chief::ChiefAction;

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

fn fingerprint(state: &WorldState) -> String {
    format!(
        "{:?}|{:?}|{:?}",
        state.state_version, state.politics.factions, state.politics.territories
    )
}

#[test]
fn a_valid_proposal_is_decided_but_never_changes_state_by_itself() {
    let mut state = builtin_state().unwrap();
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
