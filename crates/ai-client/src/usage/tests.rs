use std::time::Duration;

use llmapi::{ModelId, Provider, Tier, Usage};

use super::*;

fn record(mode: Mode, cost: Option<u64>, outcome: Outcome, at: u64) -> UsageRecord {
    UsageRecord {
        tier: Tier::Chief,
        provider: Some(Provider::OpenAi),
        model: Some(ModelId::new("m1")),
        prompt_version: None,
        prompt_hash: String::new(),
        usage: Usage {
            input_tokens: 100,
            output_tokens: 20,
            ..Usage::default()
        },
        cost_micro_usd: cost,
        estimated_live_cost_micro_usd: None,
        latency: Duration::from_millis(250),
        outcome,
        mode,
        at_unix_secs: at,
        fallback: None,
    }
}

#[test]
fn days_are_utc_calendar_dates() {
    assert_eq!(day_of(0), "1970-01-01");
    assert_eq!(day_of(1_765_843_200), "2025-12-16");
    assert_eq!(day_of(1_765_843_200 + 86_399), "2025-12-16");
    assert_eq!(day_of(1_765_843_200 + 86_400), "2025-12-17");
    assert_eq!(day_of(1_709_164_800), "2024-02-29");
    assert_eq!(month_of("2026-12-16"), "2026-12");
}

#[test]
fn live_cost_counts_and_simulated_calls_cost_nothing() {
    let live = row_of(&record(Mode::Live, Some(1234), Outcome::Ok, 0));
    assert_eq!(live.totals.cost_micro_usd, 1234);
    assert_eq!(live.totals.simulated_calls, 0);
    assert_eq!(
        (live.layer, live.provider.as_str(), live.mode.as_str()),
        (AiLayer::Chief, "openai", "live")
    );
    let unpriced = row_of(&record(Mode::Live, None, Outcome::Ok, 0));
    assert_eq!(
        (
            unpriced.totals.cost_micro_usd,
            unpriced.totals.unpriced_calls
        ),
        (0, 1)
    );
    let replay = row_of(&record(Mode::Replay, Some(0), Outcome::Ok, 0));
    assert_eq!(
        (replay.totals.cost_micro_usd, replay.totals.simulated_calls),
        (0, 1)
    );
    let failed = row_of(&record(Mode::Live, Some(0), Outcome::Error("timeout"), 0));
    assert_eq!((failed.totals.calls, failed.totals.errors), (1, 1));
}

#[test]
fn ledger_sums_per_day_and_month_and_drains_once() {
    let mut ledger = Ledger::default();
    for (cost, at) in [
        (100, 1_765_843_200),
        (200, 1_765_843_300),
        (400, 1_765_929_600),
    ] {
        ledger.add(row_of(&record(Mode::Live, Some(cost), Outcome::Ok, at)));
    }
    assert_eq!(
        ledger
            .day_total("2025-12-16", AiLayer::Chief)
            .cost_micro_usd,
        300
    );
    assert_eq!(
        ledger.month_total("2025-12", AiLayer::Chief).cost_micro_usd,
        700
    );
    assert_eq!(ledger.month_total("2025-11", AiLayer::Chief).calls, 0);
    let rows = ledger.drain();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows.iter().map(|r| r.totals.calls).sum::<u64>(), 3);
    assert!(ledger.drain().is_empty());
    ledger.restore(rows);
    assert_eq!(ledger.drain().len(), 2);
    // 누계는 내보낸 뒤에도 남는다.
    assert_eq!(ledger.month_total("2025-12", AiLayer::Chief).calls, 3);
}
