use super::*;

fn call(tokens_in: u64, tokens_out: u64, latency_ms: u64) -> CallRecord {
    CallRecord {
        tokens_in,
        tokens_out,
        latency_ms,
    }
}

#[test]
fn fresh_status_lists_all_layers_with_zeros() {
    let telemetry = AiTelemetry::new(AiMode::Off, 1000);
    let status = telemetry.status();
    assert_eq!(status.by_layer.len(), 3);
    assert!(
        status
            .by_layer
            .values()
            .all(|s| *s == LayerStats::default())
    );
    assert_eq!(status.breaker, Breaker::Closed);
    assert_eq!(
        status.budget,
        AiBudget {
            used: 0,
            limit: 1000
        }
    );
    assert!(!telemetry.view().degraded);
}

#[test]
fn counts_calls_tokens_and_fallbacks_per_layer() {
    let telemetry = AiTelemetry::new(AiMode::Mock, 10_000);
    telemetry.record_call(AiLayer::Chief, call(100, 50, 200));
    telemetry.record_call(AiLayer::Chief, call(10, 5, 400));
    telemetry.record_fallback(AiLayer::World);
    let status = telemetry.status();
    let chief = status.by_layer[&AiLayer::Chief];
    assert_eq!(
        (chief.calls, chief.tokens_in, chief.tokens_out),
        (2, 110, 55)
    );
    assert_eq!(status.by_layer[&AiLayer::World].fallbacks, 1);
    assert_eq!(status.budget.used, 165);
}

#[test]
fn p95_uses_nearest_rank() {
    let telemetry = AiTelemetry::new(AiMode::Mock, 1_000_000);
    for ms in 1..=100 {
        telemetry.record_call(AiLayer::World, call(1, 1, ms));
    }
    assert_eq!(telemetry.status().by_layer[&AiLayer::World].p95_ms, 95);
}

#[test]
fn breaker_open_or_spent_budget_marks_degraded() {
    let telemetry = AiTelemetry::new(AiMode::Live, 100);
    telemetry.set_breaker(Breaker::Open);
    assert!(telemetry.view().degraded);
    assert_eq!(telemetry.status().breaker, Breaker::Open);
    telemetry.set_breaker(Breaker::Closed);
    assert!(!telemetry.view().degraded);
    telemetry.record_call(AiLayer::Individual, call(60, 40, 10));
    assert!(telemetry.view().degraded);
}

#[test]
fn clones_share_the_same_counters() {
    let telemetry = AiTelemetry::new(AiMode::Mock, 100);
    let other = telemetry.clone();
    other.record_fallback(AiLayer::Chief);
    assert_eq!(telemetry.status().by_layer[&AiLayer::Chief].fallbacks, 1);
}
