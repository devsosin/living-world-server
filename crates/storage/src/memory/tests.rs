mod commands;

use living_world_domain::world::seed_rows;
use living_world_protocol::{EventBody, StateVersion};
use serde_json::json;

use super::*;
use crate::accounts::{NewAccount, NewSession};
use crate::model::{CharacterEvent, CharacterRecord, DocRecord, JobRecord, RoamerRecord};
use crate::port::{AccountStore, CatalogStore, CharacterRegistry};

/// 시험 캐릭터 (기록의 주인).
const CHARACTER: u64 = 1;

fn event(seq: u64) -> WorldEvent {
    WorldEvent {
        seq: EventSeq(seq),
        state_version: StateVersion(seq + 1),
        text: format!("이벤트 {seq}"),
        staging: None,
        body: EventBody::MoveCompleted {
            location: None,
            point: None,
        },
    }
}

fn stored(seq: u64) -> CharacterEvent {
    CharacterEvent {
        character_id: CHARACTER,
        event: event(seq),
    }
}

fn world(last_seq: u64) -> PersistedWorld {
    PersistedWorld {
        last_seq,
        state_version: last_seq + 1,
        game_time: 100,
        time_scale: 6.0,
        clock_running: true,
        saved_at_ms: 5,
        state: json!({"k": 1}),
        jobs: vec![JobRecord {
            ordinal: 1,
            due: 200,
            kind: "move_arrival".into(),
            owner: Some(7),
        }],
        roamers: vec![RoamerRecord {
            roamer_id: 3,
            respawn_at: Some(900),
        }],
        factions: vec![DocRecord {
            key: "redfang_orcs".into(),
            tag: String::new(),
            doc: json!({"food": 10}),
        }],
        territories: Vec::new(),
        incidents: Vec::new(),
        characters: Vec::new(),
    }
}

#[tokio::test]
async fn empty_world_loads_none() {
    assert_eq!(MemoryStorage::new().load("w").await.unwrap(), None);
}

#[tokio::test]
async fn commit_then_load_round_trips() {
    let storage = MemoryStorage::new();
    storage
        .commit("w", &[stored(1), stored(2)], &world(2))
        .await
        .unwrap();
    assert_eq!(storage.load("w").await.unwrap(), Some(world(2)));
    assert_eq!(storage.load("other").await.unwrap(), None);
}

#[tokio::test]
async fn events_page_by_seq_and_ignore_duplicates() {
    let storage = MemoryStorage::new();
    storage
        .commit("w", &[stored(1), stored(2), stored(3)], &world(3))
        .await
        .unwrap();
    storage
        .commit("w", &[stored(3), stored(4)], &world(4))
        .await
        .unwrap();
    let after = storage
        .events_after("w", CHARACTER, EventSeq(1), 2)
        .await
        .unwrap();
    assert_eq!(after.iter().map(|e| e.seq.0).collect::<Vec<_>>(), [2, 3]);
    let recent = storage.recent_events("w", CHARACTER, 3).await.unwrap();
    assert_eq!(
        recent.iter().map(|e| e.seq.0).collect::<Vec<_>>(),
        [2, 3, 4]
    );
}

#[tokio::test]
async fn each_character_has_its_own_event_stream() {
    let storage = MemoryStorage::new();
    let other = |seq| CharacterEvent {
        character_id: 2,
        event: event(seq),
    };
    storage
        .commit("w", &[stored(1), other(1), other(2)], &world(1))
        .await
        .unwrap();
    let mine = storage.recent_events("w", CHARACTER, 10).await.unwrap();
    assert_eq!(mine, vec![event(1)]);
    let theirs = storage.events_after("w", 2, EventSeq(0), 10).await.unwrap();
    assert_eq!(theirs, vec![event(1), event(2)]);
    assert!(storage.recent_events("w", 3, 10).await.unwrap().is_empty());
}

#[tokio::test]
async fn memory_catalog_applies_idempotently() {
    let storage = MemoryStorage::new();
    let mut seed = seed_rows().unwrap();
    let first = storage.apply_catalog(&seed, None).await.unwrap();
    assert_eq!(first.catalog_version, 1);
    assert!(
        storage
            .apply_catalog(&seed, None)
            .await
            .unwrap()
            .changes
            .is_empty()
    );
    seed.get_mut("shops").unwrap().remove(0);
    let next = storage.apply_catalog(&seed, None).await.unwrap();
    assert_eq!((next.catalog_version, next.changes.len()), (2, 1));
}

#[tokio::test]
async fn memory_registry_follows_the_same_owner_rules_as_postgres() {
    use living_world_domain::ids::AccountId;

    use crate::model::{AssignOutcome, CharacterRecord};
    use crate::port::CharacterRegistry;

    let storage = MemoryStorage::new();
    let mut saved = world(1);
    saved.characters = vec![CharacterRecord {
        character_id: 7,
        doc: json!({"character": {}}),
        owner: None,
    }];
    storage.commit("dev", &[], &saved).await.unwrap();
    let (alice, bob) = (AccountId::new("a"), AccountId::new("b"));
    assert_eq!(storage.characters("dev").await.unwrap()[0].owner, None);
    assert_eq!(
        storage.assign_owner("dev", 7, &alice).await.unwrap(),
        AssignOutcome::Assigned
    );
    assert_eq!(
        storage.assign_owner("dev", 7, &alice).await.unwrap(),
        AssignOutcome::AlreadyOwned
    );
    assert_eq!(
        storage.assign_owner("dev", 7, &bob).await.unwrap(),
        AssignOutcome::OwnedByOther
    );
    assert_eq!(
        storage.assign_owner("dev", 8, &bob).await.unwrap(),
        AssignOutcome::NoSuchCharacter
    );
    saved.state = json!({"k": 2});
    storage.commit("dev", &[], &saved).await.unwrap();
    assert_eq!(storage.owned_by("dev", &alice).await.unwrap(), vec![7]);
}

#[tokio::test]
async fn memory_claim_is_audited_even_when_refused() {
    use living_world_domain::ids::AccountId;

    use crate::model::{AssignOutcome, CharacterRecord};
    use crate::port::{AdminAuditStore, CharacterRegistry};

    let storage = MemoryStorage::new();
    let mut saved = world(1);
    saved.characters = vec![CharacterRecord {
        character_id: 7,
        doc: json!({"character": {}}),
        owner: None,
    }];
    storage.commit("dev", &[], &saved).await.unwrap();
    let (alice, bob) = (AccountId::new("a"), AccountId::new("b"));
    for (who, expected) in [
        (&alice, AssignOutcome::Assigned),
        (&alice, AssignOutcome::AlreadyOwned),
        (&bob, AssignOutcome::OwnedByOther),
    ] {
        assert_eq!(
            storage.claim_character("dev", 7, who, 10).await.unwrap(),
            expected
        );
    }
    let entries = storage.audit_entries("dev", 10).await.unwrap();
    let outcomes: Vec<_> = entries
        .iter()
        .map(|entry| &entry.detail["outcome"])
        .collect();
    assert_eq!(outcomes, ["owned_by_other", "already_owned", "assigned"]);
    assert_eq!(entries[0].subject, "b");
    assert_eq!(storage.owned_by("dev", &alice).await.unwrap(), vec![7]);
    assert!(storage.audit_entries("other", 10).await.unwrap().is_empty());
}

fn session_for(byte: u8, expires_at_ms: u64) -> NewSession {
    NewSession {
        token_hash: [byte; 32],
        expires_at_ms,
    }
}

#[tokio::test]
async fn accounts_sessions_and_recovery_follow_the_port_contract() {
    let storage = MemoryStorage::new();
    let account = AccountId::new("acc_1");
    let new = NewAccount {
        id: account.clone(),
        recovery_lookup: "ABCDEFGHJK".into(),
        recovery_hash: "$argon2id$stub".into(),
        session: session_for(1, 1_000),
    };
    storage.create_account(&new, 10).await.unwrap();
    assert!(storage.create_account(&new, 10).await.is_err());
    let recovery = storage.recovery_of("ABCDEFGHJK").await.unwrap().unwrap();
    assert_eq!(
        (recovery.account, recovery.hash),
        (account.clone(), "$argon2id$stub".to_owned())
    );
    assert!(storage.recovery_of("NOSUCHKEY0").await.unwrap().is_none());

    let first = storage.session(&[1; 32], 500).await.unwrap().unwrap();
    assert_eq!(
        (
            first.account.clone(),
            first.last_used_ms,
            first.expires_at_ms
        ),
        (account.clone(), 10, 1_000)
    );
    assert!(storage.session(&[1; 32], 1_000).await.unwrap().is_none());
    assert!(storage.session(&[9; 32], 500).await.unwrap().is_none());

    storage.extend_session(&[1; 32], 900, 5_000).await.unwrap();
    let slid = storage.session(&[1; 32], 2_000).await.unwrap().unwrap();
    assert_eq!((slid.last_used_ms, slid.expires_at_ms), (900, 5_000));

    storage
        .open_session(&account, &session_for(2, 100), 20)
        .await
        .unwrap();
    storage
        .open_session(&account, &session_for(3, 9_000), 6_000)
        .await
        .unwrap();
    assert!(storage.session(&[2; 32], 0).await.unwrap().is_none());
    assert!(storage.session(&[1; 32], 0).await.unwrap().is_none());
    assert_eq!(
        storage
            .session(&[3; 32], 6_001)
            .await
            .unwrap()
            .unwrap()
            .account,
        account
    );

    assert!(storage.close_session(&[3; 32]).await.unwrap());
    assert!(!storage.close_session(&[3; 32]).await.unwrap());
}

#[tokio::test]
async fn a_new_character_takes_its_owner_once_and_later_saves_never_change_it() {
    let storage = MemoryStorage::new();
    let (alice, bob) = (AccountId::new("a"), AccountId::new("b"));
    let mut saved = world(1);
    saved.characters = vec![CharacterRecord {
        character_id: 7,
        doc: json!({}),
        owner: Some(alice.clone()),
    }];
    storage.commit("dev", &[], &saved).await.unwrap();
    saved.characters[0].owner = Some(bob.clone());
    storage.commit("dev", &[], &saved).await.unwrap();
    assert_eq!(storage.owned_by("dev", &alice).await.unwrap(), vec![7]);
    assert!(storage.owned_by("dev", &bob).await.unwrap().is_empty());
}
