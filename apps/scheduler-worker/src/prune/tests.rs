use living_world_storage::{BattleRecord, BattleRecordMeta, MemoryBattleRecords, RetentionLimits};
use serde_json::json;

use super::*;

const LIMITS: RetentionLimits = RetentionLimits {
    normal: 20,
    protected: 10,
};

fn record(battle_id: u64, ended_at_ms: i64) -> BattleRecord {
    BattleRecord {
        meta: BattleRecordMeta {
            battle_id,
            character_id: 1,
            ended_at_ms,
            rule_version: 1,
            protocol_version: 1,
            format_version: 1,
            units: 2,
            ticks: 1,
            result: json!({"type": "draw"}),
            summary: String::new(),
            highlight: false,
            place: None,
            size_bytes: 0,
        },
        payload: vec![1],
        seed_log: vec![2],
    }
}

#[tokio::test]
async fn expired_records_go_once_a_day_and_fresh_ones_stay() {
    let records = MemoryBattleRecords::new();
    let now = 200 * DAY_MS;
    records
        .save_battle_record("w", &record(1, (now - 91 * DAY_MS) as i64), LIMITS)
        .await
        .unwrap();
    records
        .save_battle_record("w", &record(2, (now - 10 * DAY_MS) as i64), LIMITS)
        .await
        .unwrap();
    let mut last = None;
    assert_eq!(
        prune_if_due(&records, &mut last, now).await.unwrap(),
        Some(1)
    );
    // 같은 날에는 다시 하지 않고, 다음 날은 다시 하되 지울 것이 없다.
    assert_eq!(
        prune_if_due(&records, &mut last, now + 1000).await.unwrap(),
        None
    );
    assert_eq!(
        prune_if_due(&records, &mut last, now + DAY_MS)
            .await
            .unwrap(),
        Some(0)
    );
    assert!(records.battle_record("w", 1).await.unwrap().is_none());
    assert!(records.battle_record("w", 2).await.unwrap().is_some());
}
