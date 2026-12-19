//! 채팅 차단·신고·음소거 저장소 시험 (D-192·D-193 A): 같은 시나리오를 메모리 구현과 PostgreSQL(`#[ignore]`)에 돌린다.
#![allow(clippy::unwrap_used)]

use living_world_domain::ids::AccountId;
use living_world_storage::{
    AdminAuditStore, CHAT_MUTE_ACTION, CHAT_UNMUTE_ACTION, ChatMute, ChatStore, MemoryStorage,
    MuteKind, NewChatReport, PgStorage,
};
use serde_json::json;
use sqlx::PgPool;

fn report(reporter: u64, message_id: u64) -> NewChatReport {
    NewChatReport {
        reporter_account: Some(AccountId::new("ana")),
        reporter_character: reporter,
        target_character: 9,
        channel: "region".into(),
        message_id,
        message_text: "나쁜 말".into(),
        message_at_ms: 1_000,
        reason: "욕설".into(),
    }
}

async fn scenario(store: &(impl ChatStore + AdminAuditStore)) {
    let ana = AccountId::new("ana");
    // 차단: 되풀이는 한 줄, 다른 월드·다른 계정은 따로.
    assert!(store.add_chat_block("w", &ana, 5, 10).await.unwrap());
    assert!(!store.add_chat_block("w", &ana, 5, 11).await.unwrap());
    assert!(
        store
            .add_chat_block("w", &AccountId::new("bo"), 5, 12)
            .await
            .unwrap()
    );
    assert_eq!(store.chat_blocks("w").await.unwrap().len(), 2);
    assert!(store.chat_blocks("other").await.unwrap().is_empty());
    assert!(store.remove_chat_block("w", &ana, 5).await.unwrap());
    assert!(!store.remove_chat_block("w", &ana, 5).await.unwrap());
    assert_eq!(store.chat_blocks("w").await.unwrap().len(), 1);

    // 신고: 같은 신고자·같은 글은 처음 번호, 최신 순 목록.
    let first = store
        .add_chat_report("w", report(1, 100), 20)
        .await
        .unwrap();
    assert_eq!(
        store
            .add_chat_report("w", report(1, 100), 21)
            .await
            .unwrap(),
        first
    );
    let second = store
        .add_chat_report("w", report(2, 100), 22)
        .await
        .unwrap();
    assert_ne!(second, first);
    let mut anonymous = report(3, 101);
    anonymous.reporter_account = None;
    store.add_chat_report("w", anonymous, 23).await.unwrap();
    let listed = store.chat_reports("w", 10).await.unwrap();
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[0].report.reporter_character, 3);
    assert_eq!(listed[0].report.reporter_account, None);
    assert_eq!(listed[2].id, first);
    assert_eq!(listed[2].report, report(1, 100));
    assert_eq!(listed[2].at_ms, 20);
    assert_eq!(store.chat_reports("w", 1).await.unwrap().len(), 1);

    // 음소거: 다시 걸면 바뀌고, 설정·해제가 모두 감사 기록에 남는다 (해제할 게 없어도 시도가 남는다).
    let mute = ChatMute {
        character_id: 9,
        kind: MuteKind::Mute,
        reason: "도배".into(),
        since_ms: 30,
        until_ms: Some(90),
    };
    store.set_chat_mute("w", &mute, 30).await.unwrap();
    let suspend = ChatMute {
        kind: MuteKind::Suspend,
        until_ms: None,
        ..mute.clone()
    };
    store.set_chat_mute("w", &suspend, 40).await.unwrap();
    assert_eq!(store.chat_mutes("w").await.unwrap(), [suspend]);
    assert!(store.clear_chat_mute("w", 9, 50).await.unwrap());
    assert!(!store.clear_chat_mute("w", 9, 60).await.unwrap());
    assert!(store.chat_mutes("w").await.unwrap().is_empty());

    let audit = store.audit_entries("w", 10).await.unwrap();
    let actions: Vec<&str> = audit.iter().map(|entry| entry.action.as_str()).collect();
    assert_eq!(
        actions,
        [
            CHAT_UNMUTE_ACTION,
            CHAT_UNMUTE_ACTION,
            CHAT_MUTE_ACTION,
            CHAT_MUTE_ACTION
        ]
    );
    assert_eq!(audit[3].subject, "9");
    assert_eq!(audit[3].detail["until_ms"], json!(90));
    assert_eq!(audit[2].detail["until_ms"], json!(null));
    assert_eq!(audit[1].detail["removed"], json!(true));
    assert_eq!(audit[0].detail["removed"], json!(false));
    assert!(store.audit_entries("other", 10).await.unwrap().is_empty());
}

#[tokio::test]
async fn memory_chat_store_blocks_reports_and_mutes() {
    scenario(&MemoryStorage::new()).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "PostgreSQL 이 필요하다 (scripts/verify-db.sh)"]
async fn postgres_chat_store_blocks_reports_and_mutes(pool: PgPool) {
    scenario(&PgStorage::from_pool(pool)).await;
}
