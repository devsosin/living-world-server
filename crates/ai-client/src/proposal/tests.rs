use living_world_domain::event::SPAWNABLE_TEMPLATES;
use living_world_domain::ids::FactionId;
use living_world_domain::time::GameTime;
use living_world_domain::world::{StaticWorld, static_world};
use living_world_protocol::{AiLayer, ProposalBody, ProposalEnvelope, RejectReason};
use living_world_rules::chief::{ChiefAction, SupplyKind};

use super::*;

struct Fixture {
    world: StaticWorld,
}

impl Fixture {
    fn new() -> Fixture {
        Fixture {
            world: static_world().unwrap(),
        }
    }

    fn ctx(&self) -> ValidationContext<'_> {
        ValidationContext {
            state_version: 100,
            max_stale_versions: 50,
            now: GameTime(10_000_000),
            factions: &self.world.factions,
            territories: &self.world.territories,
            regions: &self.world.map.regions,
            events: &[],
            risk: 20,
            trade_blocked: false,
        }
    }

    fn orc(&self) -> String {
        self.world.factions[0].id.0.clone()
    }

    fn other(&self) -> String {
        self.world.factions[1].id.0.clone()
    }
}

fn envelope(id: &str, proposer: &str, version: u64, body: ProposalBody) -> ProposalEnvelope {
    let layer = match body {
        ProposalBody::Chief { .. } => AiLayer::Chief,
        ProposalBody::World { .. } => AiLayer::World,
    };
    ProposalEnvelope {
        proposal_id: id.into(),
        layer,
        proposer: proposer.into(),
        based_on_version: version,
        body,
    }
}

fn wait() -> ProposalBody {
    ProposalBody::Chief {
        action: ChiefAction::Wait,
    }
}

#[test]
fn a_legal_chief_proposal_is_accepted_and_logged_as_ai() {
    let fx = Fixture::new();
    let env = envelope("p1", &fx.orc(), 100, wait());
    let result = validate(&env, &fx.ctx(), &mut SeenProposals::new());
    assert!(matches!(result, Ok(Accepted::Chief { .. })));
    let record = decided(&env, &result);
    assert!(record.accepted);
    assert_eq!(record.reject_reason, None);
}

#[test]
fn rule_violations_are_rejected_with_a_reason() {
    let fx = Fixture::new();
    let ctx = fx.ctx();
    let mut seen = SeenProposals::new();
    let cases = [
        (
            ChiefAction::Attack {
                target: FactionId("no_such_faction".into()),
            },
            RejectReason::UnknownFaction,
        ),
        (
            ChiefAction::Scout {
                target: FactionId(fx.orc()),
            },
            RejectReason::ChiefRule,
        ),
    ];
    for (index, (action, expected)) in cases.into_iter().enumerate() {
        let env = envelope(
            &format!("v{index}"),
            &fx.orc(),
            100,
            ProposalBody::Chief { action },
        );
        let result = validate(&env, &ctx, &mut seen);
        assert_eq!(result, Err(expected));
        assert_eq!(
            decided(&env, &result).reject_reason.as_deref(),
            Some(expected.code())
        );
    }
}

#[test]
fn unknown_proposer_is_rejected() {
    let fx = Fixture::new();
    let env = envelope("p1", "ghost", 100, wait());
    assert_eq!(
        validate(&env, &fx.ctx(), &mut SeenProposals::new()),
        Err(RejectReason::UnknownProposer)
    );
}

#[test]
fn stale_and_future_versions_are_rejected() {
    let fx = Fixture::new();
    let mut seen = SeenProposals::new();
    let stale = envelope("a", &fx.orc(), 49, wait());
    assert_eq!(
        validate(&stale, &fx.ctx(), &mut seen),
        Err(RejectReason::StaleVersion)
    );
    let future = envelope("b", &fx.orc(), 101, wait());
    assert_eq!(
        validate(&future, &fx.ctx(), &mut seen),
        Err(RejectReason::StaleVersion)
    );
    let edge = envelope("c", &fx.orc(), 50, wait());
    assert!(validate(&edge, &fx.ctx(), &mut seen).is_ok());
}

#[test]
fn the_same_proposal_id_is_evaluated_once() {
    let fx = Fixture::new();
    let mut seen = SeenProposals::new();
    let env = envelope("same", &fx.orc(), 100, wait());
    assert!(validate(&env, &fx.ctx(), &mut seen).is_ok());
    assert_eq!(
        validate(&env, &fx.ctx(), &mut seen),
        Err(RejectReason::Duplicate)
    );
}

#[test]
fn world_proposals_stay_inside_the_server_templates() {
    let fx = Fixture::new();
    let region = fx.world.map.regions[0].id.0.clone();
    let mut seen = SeenProposals::new();
    let world = |template: &str, region: &str, factions: Vec<String>| ProposalBody::World {
        template_id: template.into(),
        region_id: region.into(),
        factions,
    };
    let bad_template = envelope("t", "world", 100, world("meteor_strike", &region, vec![]));
    assert_eq!(
        validate(&bad_template, &fx.ctx(), &mut seen),
        Err(RejectReason::UnknownTemplate)
    );
    let bad_region = envelope("r", "world", 100, world("scout_patrol", "nowhere", vec![]));
    assert_eq!(
        validate(&bad_region, &fx.ctx(), &mut seen),
        Err(RejectReason::UnknownRegion)
    );
    let bad_faction = envelope(
        "f",
        "world",
        100,
        world("scout_patrol", &region, vec!["ghost".into()]),
    );
    assert_eq!(
        validate(&bad_faction, &fx.ctx(), &mut seen),
        Err(RejectReason::UnknownFaction)
    );
}

#[test]
fn a_world_proposal_that_passes_the_event_rules_becomes_a_plan() {
    let fx = Fixture::new();
    let mut accepted = 0;
    // 허용 템플릿 중 어느 하나는 안전 지역 보호·쿨다운에 걸리지 않는 지역이 있다.
    for (index, region) in fx.world.map.regions.iter().enumerate() {
        let env = envelope(
            &format!("w{index}"),
            "world",
            100,
            ProposalBody::World {
                template_id: SPAWNABLE_TEMPLATES[0].into(),
                region_id: region.id.0.clone(),
                factions: vec![fx.orc()],
            },
        );
        if let Ok(Accepted::World(plan)) = validate(&env, &fx.ctx(), &mut SeenProposals::new()) {
            assert_eq!(plan.region, region.id);
            accepted += 1;
        }
    }
    assert!(accepted > 0);
}

#[test]
fn parse_rejects_bad_json_unknown_fields_and_wrong_layer() {
    assert_eq!(
        parse_body(AiLayer::Chief, "{ not json"),
        Err(RejectReason::SchemaInvalid)
    );
    assert_eq!(
        parse_body(
            AiLayer::Chief,
            r#"{"type":"chief","action":{"action":"nuke"}}"#
        ),
        Err(RejectReason::SchemaInvalid)
    );
    assert_eq!(
        parse_body(
            AiLayer::World,
            r#"{"type":"world","template_id":"a","region_id":"b","gold":9}"#
        ),
        Err(RejectReason::SchemaInvalid)
    );
    assert_eq!(
        parse_body(
            AiLayer::World,
            r#"{"type":"chief","action":{"action":"wait"}}"#
        ),
        Err(RejectReason::LayerMismatch)
    );
    let ok = parse_body(
        AiLayer::Chief,
        r#"{"type":"chief","action":{"action":"supply","kind":"food"}}"#,
    );
    assert_eq!(
        ok,
        Ok(ProposalBody::Chief {
            action: ChiefAction::Supply {
                kind: SupplyKind::Food
            }
        })
    );
}

#[test]
fn requests_use_the_layer_tier_prompt_version_and_a_schema() {
    let fx = Fixture::new();
    let brief = ChiefBrief {
        proposer: fx.orc(),
        factions: vec![FactionBrief {
            id: fx.other(),
            food: 1,
            troops: 2,
        }],
        risk: 3,
        trade_blocked: false,
    };
    let request = chief_request(&brief);
    assert_eq!(request.tier, llmapi::Tier::Chief);
    assert_eq!(request.prompt_version.as_deref(), Some(PROMPT_CHIEF));
    assert!(request.json_schema.is_some());
    let world = world_request(&WorldBrief {
        templates: vec![],
        regions: vec![],
        factions: vec![],
        recent_events: vec![],
    });
    assert_eq!(world.tier, llmapi::Tier::World);
    assert_eq!(world.prompt_version.as_deref(), Some(PROMPT_WORLD));
}
