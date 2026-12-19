//! 캐릭터별 개인 상태 저장 (SRV-511, D-185) · 옛 단일 캐릭터 저장본의 보존 이행 (D-184).

use std::sync::Arc;

use living_world_domain::EntityId;
use living_world_domain::ids::AccountId;
use living_world_protocol::EventSeq;
use living_world_storage::{CharacterRegistry, MemoryStorage, PersistedWorld, WorldStorage};
use serde_json::Value;

use super::{NOW, base, changed, restore};
use crate::world::EnrollError;
use crate::world::persist::doc::{capture, same_state, starting_character};
use crate::world::persist::open;
use crate::world::types::WorldState;

/// 개인 상태 키: 월드 문서에 남으면 안 되고 캐릭터 문서에만 있어야 한다.
const PERSONAL_KEYS: [&str; 7] = [
    "character",
    "army",
    "pending",
    "travel",
    "codex",
    "pending_loot",
    "stamina_mark",
];

/// 캐릭터 행이 생기기 전의 엔진이 저장한 모양: 개인 상태가 월드 문서 안에 함께 들어 있고 캐릭터 행이 없다.
fn saved_before_characters(state: &WorldState) -> PersistedWorld {
    let mut saved = capture(state, NOW).unwrap();
    let Value::Object(personal) = saved.characters.remove(0).doc else {
        panic!("개인 상태는 객체다");
    };
    saved.state.as_object_mut().unwrap().extend(personal);
    saved
}

#[test]
fn personal_and_shared_state_are_saved_apart() {
    let state = changed();
    let saved = capture(&state, NOW).unwrap();
    let shared = saved.state.as_object().unwrap();
    for key in PERSONAL_KEYS {
        assert!(!shared.contains_key(key), "{key} 가 월드 문서에 있다");
    }
    assert!(shared.contains_key("world_seed") && shared.contains_key("rng"));
    assert_eq!(saved.characters.len(), 1);
    assert_eq!(saved.characters[0].character_id, state.character.id.0);
    let doc = saved.characters[0].doc.as_object().unwrap();
    assert!(doc.contains_key("character") && doc.contains_key("army"));
    assert!(!doc.contains_key("world_seed"));
}

#[test]
fn a_save_from_before_characters_restores_the_same_character_and_moves_it_to_a_row() {
    let state = changed();
    let old = saved_before_characters(&state);
    assert!(old.characters.is_empty());
    let restored = restore(base(), &old, state.events.since(EventSeq(0))).unwrap();
    assert_eq!(restored.character, state.character);
    assert_eq!(restored.army.units(), state.army.units());
    assert_eq!(
        restored.encounter_cooldown_until,
        state.encounter_cooldown_until
    );
    // 다음 저장이 같은 캐릭터를 행으로 쓰고, 월드 문서에서는 개인 상태가 빠진다.
    let moved = capture(&restored, NOW).unwrap();
    assert_eq!(moved.characters.len(), 1);
    assert_eq!(moved.characters[0].character_id, state.character.id.0);
    assert!(!moved.state.as_object().unwrap().contains_key("character"));
    assert!(same_state(&moved, &capture(&state, NOW).unwrap()));
}

#[tokio::test]
async fn the_old_character_stays_unowned_through_the_migration_and_later_saves() {
    let state = changed();
    let storage = Arc::new(MemoryStorage::new());
    storage
        .commit("dev", &[], &saved_before_characters(&state))
        .await
        .unwrap();
    let port: Arc<dyn WorldStorage> = storage.clone();
    let opened = open(&port, "dev", base()).await.unwrap();
    assert_eq!(opened.state.character, state.character);
    // 첫 저장 전에는 행이 없다. 저장하면 소유 없는 행이 하나 생긴다.
    assert!(storage.characters("dev").await.unwrap().is_empty());
    storage
        .commit("dev", &[], &capture(&opened.state, NOW).unwrap())
        .await
        .unwrap();
    let all = storage.characters("dev").await.unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(
        (all[0].character_id, all[0].owner.clone()),
        (state.character.id.0, None)
    );
    // 소유를 묶은 뒤 다시 저장해도 소유와 캐릭터는 그대로다.
    let owner = AccountId::new("acc_owner");
    storage
        .assign_owner("dev", state.character.id.0, &owner)
        .await
        .unwrap();
    storage
        .commit("dev", &[], &capture(&opened.state, NOW).unwrap())
        .await
        .unwrap();
    assert_eq!(
        storage.owned_by("dev", &owner).await.unwrap(),
        vec![state.character.id.0]
    );
    let again = open(&port, "dev", base()).await.unwrap();
    assert_eq!(again.state.character, state.character);
}

#[test]
fn a_new_character_starts_at_the_kingdom_start_and_leaves_the_others_alone() {
    let template = base();
    let mut state = changed();
    let mut saved = capture(&state, NOW).unwrap();
    let id = EntityId(state.last_entity + 1);
    saved
        .characters
        .push(starting_character(&template, id, "신입").unwrap());
    // 활성으로 되살아나는 것은 번호가 가장 작은 기존 캐릭터다.
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.character, state.character);
    // 신규 캐릭터 문서는 시작 상태다: 이름·번호만 다르고 위치는 템플릿과 같다.
    state.character = restored.character;
    let fresh = starting_character(&template, id, "신입").unwrap();
    assert_eq!(fresh.character_id, id.0);
    assert_eq!(fresh.doc["character"]["name"], "신입");
    assert_eq!(
        fresh.doc["character"]["position"],
        serde_json::to_value(&template.character.position).unwrap()
    );
    assert_eq!(fresh.doc["character"]["level"], template.character.level);
}

#[test]
fn every_character_and_their_job_owner_survive_a_restart() {
    use crate::world::roster::Personal;
    use crate::world::scheduler::JobKind;
    use living_world_domain::time::GameTime;

    let mut state = changed();
    let first = state.character.id.0;
    let mut other = base();
    other.character.id = EntityId(2_000_001);
    other.character.gold = 77;
    other.state_version = living_world_protocol::StateVersion(3);
    assert!(state.admit(Personal::of(other), None));
    state.activate(2_000_001);
    state.jobs.schedule(GameTime(9_500), JobKind::RestEnd);
    state.focus_primary();
    let saved = capture(&state, NOW).unwrap();
    assert_eq!(saved.characters.len(), 2);
    let restored = restore(base(), &saved, state.events.since(EventSeq(0))).unwrap();
    assert_eq!(restored.roster.primary(), first);
    assert_eq!(
        restored.roster.ids().collect::<Vec<_>>(),
        [first, 2_000_001]
    );
    let mut restored = restored;
    assert!(restored.activate(2_000_001));
    assert_eq!(restored.character.gold, 77);
    assert_eq!(
        restored.state_version,
        living_world_protocol::StateVersion(3)
    );
    assert!(
        restored
            .jobs
            .entries()
            .iter()
            .any(|job| job.kind == JobKind::RestEnd && job.owner == Some(2_000_001))
    );
    restored.focus_primary();
    assert!(same_state(&capture(&restored, NOW).unwrap(), &saved));
}

#[test]
fn a_party_survives_a_restart_with_every_member_offline() {
    use living_world_domain::party::Presence;
    use living_world_rules::party::{PartyChange, accept, create, invite};

    let mut state = changed();
    let (leader, guest) = (EntityId(1), EntityId(2));
    create(&mut state.parties, leader).unwrap();
    let sent = invite(&mut state.parties, leader, guest, 1_000).unwrap();
    let PartyChange::InviteSent { invite, .. } = sent[0] else {
        panic!("초대가 가야 한다");
    };
    accept(&mut state.parties, guest, invite, 2_000).unwrap();
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, vec![]).unwrap();
    let party = &restored.parties.parties[0];
    assert_eq!(party.members.len(), 2);
    assert!(party.members.iter().all(|member| matches!(
        member.presence,
        Presence::Offline { since_ms } if since_ms == NOW.server_time_ms
    )));
    assert_eq!(restored.parties.last_invite, state.parties.last_invite);
}

#[tokio::test]
async fn an_enrolled_character_starts_fresh_is_saved_with_its_owner_and_survives_a_restart() {
    use living_world_storage::CharacterRegistry;

    let mut state = changed();
    let template = base();
    let ana = AccountId::new("acc_ana");
    let id = state.enroll("신입", ana.clone(), NOW.game_time).unwrap();
    assert_eq!(id, state.last_entity);
    assert_eq!(state.roster.owner_of(id), Some(&ana));
    assert_eq!(state.character_name(id), Some("신입"));
    // 시작 상태: 위치는 템플릿(왕국 시작 지점)과 같고, 다른 캐릭터(기본 캐릭터)는 그대로다.
    let fresh = state.personal_of(id).unwrap();
    assert_eq!(fresh.character.position, template.character.position);
    assert_eq!(fresh.character.level, template.character.level);
    assert_ne!(fresh.character.id, state.character.id);
    // 개인 주기 작업이 이 캐릭터의 것으로 예약된다.
    let owned_jobs = state
        .jobs
        .entries()
        .into_iter()
        .filter(|job| job.owner == Some(id))
        .count();
    assert_eq!(owned_jobs, 3);

    // 저장하면 소유가 새 행에 실리고, 다시 저장해도 바뀌지 않는다.
    let storage = Arc::new(MemoryStorage::new());
    let saved = capture(&state, NOW).unwrap();
    let record = saved
        .characters
        .iter()
        .find(|r| r.character_id == id)
        .unwrap();
    assert_eq!(record.owner.as_ref(), Some(&ana));
    storage.commit("dev", &[], &saved).await.unwrap();
    assert_eq!(storage.owned_by("dev", &ana).await.unwrap(), vec![id]);
    let restored = restore(base(), &saved, Default::default()).unwrap();
    assert_eq!(restored.roster.ids().count(), 2);
}

#[test]
fn enrolling_respects_names_the_cap_and_the_switch() {
    use crate::world::roster::{SignupError, SignupPolicy};

    let mut state = changed();
    let taken = state.character.name.clone();
    let ana = AccountId::new("acc_ana");
    assert_eq!(
        state.enroll(&taken, ana.clone(), NOW.game_time),
        Err(EnrollError::NameTaken)
    );
    state.roster.set_signup(SignupPolicy {
        open: false,
        max_players: 50,
    });
    assert_eq!(
        state.enroll("신입", ana.clone(), NOW.game_time),
        Err(EnrollError::Signup(SignupError::Closed))
    );
    state.roster.set_signup(SignupPolicy {
        open: true,
        max_players: 1,
    });
    assert_eq!(
        state.enroll("신입", ana.clone(), NOW.game_time),
        Err(EnrollError::Signup(SignupError::Full))
    );
    assert_eq!(
        state.roster.ids().count(),
        1,
        "거절된 가입은 아무것도 더하지 않는다"
    );
    assert_eq!(state.last_entity, changed().last_entity);
}
