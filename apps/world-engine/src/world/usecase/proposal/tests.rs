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

mod world_ai {
    use living_world_ai_client::AiTelemetry;
    use living_world_protocol::{AiMode, EventBody};

    use super::*;
    use crate::world::faction::TICK_SECONDS;
    use crate::world::usecase::settle::settle_due;

    const START: u64 = 63_189_600;

    fn run_ticks_from(state: &mut WorldState, from: u64, count: u64) {
        for n in from..from + count {
            settle_due(state, GameTime(START + n * TICK_SECONDS));
        }
    }

    fn on() -> WorldState {
        let mut state = builtin_state().unwrap();
        state.ai = AiTelemetry::new(AiMode::Mock, 1_000_000);
        state
    }

    fn world_proposal(id: &str, version: u64, template: &str, region: &str) -> ProposalEnvelope {
        ProposalEnvelope {
            proposal_id: id.into(),
            layer: AiLayer::World,
            proposer: "world".into(),
            based_on_version: version,
            body: ProposalBody::World {
                template_id: template.into(),
                region_id: region.into(),
                factions: vec![],
            },
        }
    }

    fn started(state: &WorldState) -> usize {
        state
            .events
            .since(living_world_protocol::EventSeq(0))
            .iter()
            .filter(|event| matches!(event.body, EventBody::WorldEventStarted { .. }))
            .count()
    }

    #[test]
    fn a_valid_world_proposal_starts_the_event_through_the_rule_path() {
        let mut state = on();
        let version = state.state_version.0;
        let record = evaluate_in(
            &mut state,
            &world_proposal("w1", version, "scout_patrol", "gray_borderlands"),
            GameTime(START),
        );
        assert!(record.accepted, "{record:?}");
        assert_eq!(started(&state), 1);
        let event = state.politics.events.last().unwrap();
        assert_eq!(event.template.0, "scout_patrol");
        // 세력을 비워 보내면 그 지역을 통제하는 세력이 참여한다.
        assert_eq!(event.factions.len(), 1);
        assert!(state.state_version.0 > version);
        assert_eq!(state.politics.ai_events.len(), 1);
    }

    #[test]
    fn off_unknown_template_busy_region_and_the_daily_budget_are_all_rejected() {
        let mut state = builtin_state().unwrap();
        let version = state.state_version.0;
        let off = evaluate_in(
            &mut state,
            &world_proposal("a", version, "scout_patrol", "gray_borderlands"),
            GameTime(START),
        );
        assert_eq!(off.reject_reason.as_deref(), Some("not_enabled"));
        assert_eq!(started(&state), 0);

        let mut state = on();
        let version = state.state_version.0;
        let now = GameTime(START);
        let unknown = evaluate_in(
            &mut state,
            &world_proposal("b", version, "meteor_strike", "gray_borderlands"),
            now,
        );
        assert_eq!(unknown.reject_reason.as_deref(), Some("unknown_template"));
        let first = evaluate_in(
            &mut state,
            &world_proposal("c", version, "scout_patrol", "gray_borderlands"),
            now,
        );
        assert!(first.accepted);
        let busy = evaluate_in(
            &mut state,
            &world_proposal("d", version, "monster_surge", "gray_borderlands"),
            now,
        );
        assert_eq!(busy.reject_reason.as_deref(), Some("event_rule"));
        let second = evaluate_in(
            &mut state,
            &world_proposal("e", version, "monster_surge", "south_marsh"),
            now,
        );
        assert!(second.accepted, "{second:?}");
        // 하루 예산(2건)을 넘으면 규칙에 맞아도 거부한다.
        let over = evaluate_in(
            &mut state,
            &world_proposal("f", version, "wounded_traveler", "north_woods"),
            now,
        );
        assert_eq!(over.reject_reason.as_deref(), Some("content_budget"));
        assert_eq!(started(&state), 2);
        // 하루가 지나면 예산이 돌아온다.
        let later = evaluate_in(
            &mut state,
            &world_proposal("g", version, "wounded_traveler", "north_woods"),
            GameTime(START + 25 * 3600),
        );
        assert!(later.accepted, "{later:?}");
    }

    #[test]
    fn an_event_opened_by_the_ai_resolves_like_any_other_with_or_without_ai() {
        let mut ai = on();
        let version = ai.state_version.0;
        let record = evaluate_in(
            &mut ai,
            &world_proposal("w", version, "scout_patrol", "gray_borderlands"),
            GameTime(START),
        );
        assert!(record.accepted);
        run_ticks_from(&mut ai, 1, 12);
        let id = ai.politics.events[0].id.clone();
        assert!(
            ai.politics.event(&id).unwrap().state.is_terminal(),
            "AI 가 연 사건도 끝까지 해결된다"
        );
        // AI 없이: 규칙만으로 시작한 사건도 같은 길로 끝난다.
        let mut rules = builtin_state().unwrap();
        run_ticks_from(&mut rules, 1, 12);
        assert!(rules.politics.events.iter().any(|e| e.state.is_terminal()));
    }
}
