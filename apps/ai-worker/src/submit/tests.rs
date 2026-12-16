use std::sync::Arc;

use living_world_ai_client::{
    AiConfig, AiGateway, AiTelemetry, ChiefBrief, FactionBrief, MockBehavior, MockLlm,
    chief_request,
};
use living_world_protocol::AiMode;
use living_world_storage::{CommandQueue, MemoryStorage};

use super::*;

fn gateway(behavior: MockBehavior, mode: AiMode) -> AiGateway {
    let config = AiConfig {
        mode,
        ..AiConfig::default()
    };
    AiGateway::new(
        Some(Arc::new(MockLlm::new(behavior))),
        config.clone(),
        AiTelemetry::from_config(&config),
    )
}

fn job() -> ProposalJob {
    ProposalJob {
        world_id: "dev".into(),
        layer: AiLayer::Chief,
        proposer: "redfang_orcs".into(),
        based_on_version: 7,
    }
}

fn request() -> LlmRequest {
    chief_request(&ChiefBrief {
        proposer: "redfang_orcs".into(),
        factions: vec![
            FactionBrief {
                id: "redfang_orcs".into(),
                food: 10,
                troops: 10,
            },
            FactionBrief {
                id: "kingdom".into(),
                food: 10,
                troops: 10,
            },
        ],
        risk: 10,
        trade_blocked: false,
    })
}

#[tokio::test]
async fn a_valid_answer_is_queued_once_as_a_proposal_command() {
    let gw = gateway(MockBehavior::Valid, AiMode::Mock);
    let queue = MemoryStorage::new();
    let first = propose_and_submit(&gw, &queue, &job(), request(), 0)
        .await
        .unwrap();
    assert!(matches!(first, Submitted::Queued(_)));
    // 같은 작업을 다시 제출해도(주기 하한 뒤) 같은 제안 ID 라 한 번만 들어간다.
    let again = propose_and_submit(&gw, &queue, &job(), request(), 120_000)
        .await
        .unwrap();
    assert!(matches!(again, Submitted::Duplicate(_)));
    let claimed = queue.claim("dev", "engine", 100, 0).await.unwrap().unwrap();
    assert_eq!(claimed.kind, "proposal");
    assert_eq!(claimed.payload["proposer"], "redfang_orcs");
    assert_eq!(claimed.payload["based_on_version"], 7);
}

#[tokio::test]
async fn off_or_broken_ai_submits_nothing_and_the_game_goes_on() {
    let queue = MemoryStorage::new();
    let off = AiGateway::new(None, AiConfig::default(), AiTelemetry::default());
    let result = propose_and_submit(&off, &queue, &job(), request(), 0).await;
    assert!(matches!(
        result,
        Err(SubmitError::Fallback(Fallback::Disabled))
    ));
    let broken = gateway(MockBehavior::Malformed, AiMode::Mock);
    let result = propose_and_submit(&broken, &queue, &job(), request(), 0).await;
    assert!(matches!(
        result,
        Err(SubmitError::Fallback(Fallback::Rejected(_)))
    ));
    assert!(
        queue
            .claim("dev", "engine", 100, 0)
            .await
            .unwrap()
            .is_none()
    );
}
