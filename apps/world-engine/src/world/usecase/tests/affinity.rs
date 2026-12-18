//! NPC 호감도 (design/35 §3, D-155 B, SRV-423): 값은 서버만 알고 구간 ID 만 밖으로 나간다.

use living_world_domain::character::SECONDS_PER_DAY;
use living_world_domain::ids::LocationId;
use living_world_domain::npc::{AffinityBand, NpcAffinity};
use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{ActionId, EventBody, EventSeq};

use super::fixture::{Fixture, fixture, request};
use crate::world::repository::{ClientSignal, builtin_state};
use crate::world::types::WorldState;
use crate::world::usecase::activity::{Activity, apply};
use crate::world::usecase::snapshot;

const HEIDEL: &str = "class_instructor";

fn strike(state: &mut WorldState, day: u64) -> Vec<(String, EventBody)> {
    state.activity_time = GameTime(day * SECONDS_PER_DAY + 100);
    apply(state, Activity::DummyStrike { weapon: None })
}

fn value(state: &WorldState) -> u32 {
    state.character.affinity.first().map_or(0, |a| a.value)
}

fn at_gate(level: u32) -> WorldState {
    let mut state = builtin_state().unwrap();
    state.character.level = level;
    state.character.position = Position::AtNode {
        location: LocationId::new("gate"),
    };
    state
}

#[test]
fn fifty_strikes_at_the_open_window_give_one_point_three_a_day_and_nothing_outside() {
    let mut state = at_gate(5);
    for _ in 0..49 {
        strike(&mut state, 2);
    }
    assert_eq!(value(&state), 0);
    strike(&mut state, 2);
    assert_eq!(value(&state), 1);
    for _ in 0..500 {
        strike(&mut state, 2);
    }
    assert_eq!(value(&state), 3, "하루 +3");
    // 구간을 지난 레벨·다른 정착지에서는 창이 닫혀 있어 오르지 않는다.
    let mut late = at_gate(21);
    let mut away = at_gate(5);
    away.character.position = Position::AtNode {
        location: LocationId::new("arden_farm"),
    };
    for _ in 0..200 {
        strike(&mut late, 2);
        strike(&mut away, 2);
    }
    assert!(late.character.affinity.is_empty() && away.character.affinity.is_empty());
}

#[tokio::test]
async fn strikes_without_a_connection_do_not_count() {
    let f = fixture();
    let clock = f.clock.clone();
    let count = f
        .store
        .run(move |state| {
            state.signal = ClientSignal::tracked(clock);
            for _ in 0..100 {
                strike(state, 2);
            }
            state.character.affinity.len()
        })
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn crossing_a_band_edge_says_so_with_the_band_id_only() {
    let mut state = at_gate(5);
    let mut record = NpcAffinity::new(HEIDEL);
    record.value = 19;
    record.hits = 49;
    state.character.affinity.push(record);
    let events = strike(&mut state, 2);
    let bond: Vec<_> = events
        .iter()
        .filter_map(|(_, body)| match body {
            EventBody::NpcBondChanged { npc_id, band } => Some((npc_id.0.clone(), *band)),
            _ => None,
        })
        .collect();
    assert_eq!(bond, [(HEIDEL.to_owned(), AffinityBand::Acquaintance)]);
    let json =
        serde_json::to_string(&events.iter().map(|(_, body)| body).collect::<Vec<_>>()).unwrap();
    assert!(!json.contains("\"value\"") && !json.contains("20"));
}

async fn talk(f: &Fixture, key: &str) {
    let version = f.version().await.0;
    f.act(request(ActionId::TalkNpc, Some(HEIDEL), version, key))
        .await
        .unwrap();
}

async fn first_line(f: &Fixture) -> (String, Option<AffinityBand>) {
    f.store
        .run(|s| s.events.since(EventSeq(0)))
        .await
        .unwrap()
        .into_iter()
        .rev()
        .find_map(|event| match event.body {
            EventBody::DialogueLine { line, tone, .. } => Some((line.text, tone)),
            _ => None,
        })
        .unwrap()
}

#[tokio::test]
async fn the_greeting_follows_the_band_and_the_tone_hint_carries_the_band_id() {
    let f = fixture();
    f.set_encounter(false).await;
    talk(&f, "a").await;
    let (stranger_text, tone) = first_line(&f).await;
    assert!(stranger_text.starts_with("모험가인가"), "{stranger_text}");
    assert_eq!(tone, Some(AffinityBand::Stranger));
    // 첫 대화는 +1 이고 한 번뿐이다.
    let value_after_first = f.store.run(|s| value(s)).await.unwrap();
    assert_eq!(value_after_first, 1);
    f.store
        .run(|s| {
            s.character.affinity[0].value = 55;
            let id = s.dialogue.active.as_ref().unwrap().id.clone();
            s.dialogue.active = None;
            s.dialogue.last_closed = Some(id);
        })
        .await
        .unwrap();
    talk(&f, "b").await;
    let (trusted_text, tone) = first_line(&f).await;
    assert_ne!(trusted_text, stranger_text);
    assert_eq!(tone, Some(AffinityBand::Trusted));
    assert_eq!(
        f.store.run(|s| value(s)).await.unwrap(),
        55,
        "두 번째 대화는 오르지 않는다"
    );
}

#[tokio::test]
async fn the_snapshot_shows_the_band_id_never_the_value() {
    let f = fixture();
    f.store
        .run(|s| {
            let mut record = NpcAffinity::new(HEIDEL);
            record.value = 63;
            s.character.affinity.push(record);
        })
        .await
        .unwrap();
    let view = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    let heidel = view
        .npcs_here
        .iter()
        .find(|n| n.npc_id.0 == HEIDEL)
        .unwrap();
    assert_eq!(heidel.bond, Some(AffinityBand::Trusted));
    let captain = view
        .npcs_here
        .iter()
        .find(|n| n.npc_id.0 == "gate_captain")
        .unwrap();
    assert_eq!(
        captain.bond, None,
        "호감도를 쌓지 않는 NPC 에는 구간이 없다"
    );
    let json = serde_json::to_string(&view).unwrap();
    assert!(!json.contains("affinity"), "호감도 기록은 어디에도 없다");
    let npcs = serde_json::to_string(&view.npcs_here).unwrap();
    assert!(!npcs.contains("63"), "값은 NPC 목록에 없다: {npcs}");
}

#[test]
fn old_saves_start_with_no_affinity_and_new_ones_round_trip() {
    use living_world_domain::character::Character;
    let mut state = at_gate(5);
    for _ in 0..50 {
        strike(&mut state, 1);
    }
    let json = serde_json::to_string(&state.character).unwrap();
    let loaded: Character = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.affinity, state.character.affinity);
    let mut value = serde_json::to_value(&state.character).unwrap();
    value.as_object_mut().unwrap().remove("affinity");
    let old: Character = serde_json::from_value(value).unwrap();
    assert!(old.affinity.is_empty());
}
