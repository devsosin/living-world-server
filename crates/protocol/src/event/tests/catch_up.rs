use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::*;

fn roundtrip<T: Serialize + DeserializeOwned>(raw: &str) -> T {
    let json: Value = serde_json::from_str(raw).unwrap();
    let parsed: T = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), json);
    parsed
}

fn payload(event: &WorldEvent) -> &CatchUp {
    let EventBody::CatchUpCompleted(payload) = &event.body else {
        panic!("catch_up_completed 이어야 한다");
    };
    payload
}

#[test]
fn restart_summary_roundtrips_with_highlights_in_importance_order() {
    let event: WorldEvent = roundtrip(include_str!(
        "../../../fixtures/catch_up/event_catch_up_completed_restart.json"
    ));
    assert_eq!(event.body.kind(), EventKind::CatchUpCompleted);
    let summary = payload(&event);
    assert_eq!(summary.reason, CatchUpReason::Restart);
    assert_eq!(summary.away_game_seconds, 19_800);
    assert_eq!(summary.omitted, 0);
    let order: Vec<u8> = summary.highlights.iter().map(|h| h.importance).collect();
    assert_eq!(order, vec![90, 75, 50]);
    assert_eq!(summary.highlights[0].seq, None);
}

#[test]
fn reconnect_summary_is_capped_and_reports_what_was_omitted() {
    let event: WorldEvent = roundtrip(include_str!(
        "../../../fixtures/catch_up/event_catch_up_completed_reconnect_capped.json"
    ));
    let summary = payload(&event);
    assert_eq!(summary.reason, CatchUpReason::Reconnect);
    assert_eq!(summary.highlights.len(), 5);
    assert_eq!(summary.omitted, 2);
}

#[test]
fn unknown_highlight_kinds_read_as_other_so_old_clients_still_show_the_text() {
    let raw = r#"{"kind":"future_kind","text":"새 종류","importance":10}"#;
    let highlight: Highlight = serde_json::from_str(raw).unwrap();
    assert_eq!(highlight.kind, HighlightKind::Other);
    assert_eq!(highlight.text, "새 종류");
}
