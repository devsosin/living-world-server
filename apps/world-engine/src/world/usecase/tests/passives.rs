//! 단련(걷기·맷집) 시험 (design/33, SRV-187): 서버가 계산한 이동 시간·피격만 카운터를 올리고 상한이 막는다.

use living_world_domain::ids::ItemId;
use living_world_protocol::{EventBody, EventSeq, MoveMode};
use living_world_rules::passive::{passive_phrase, passive_progress};

use super::fixture::{fixture, go};
use super::outcome::{fight, world};
use crate::world::usecase::outcome::apply;
use crate::world::usecase::snapshot;

#[tokio::test]
async fn a_finished_walk_counts_game_minutes_and_running_counts_one_and_a_half_times() {
    let f = fixture();
    f.set_encounter(false).await;
    // 숲까지 걸어서 30 분.
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(300);
    f.settle().await;
    let walked = f
        .store
        .run(|state| state.character.passives.walking_minutes())
        .await
        .unwrap();
    assert_eq!(walked, 30);
    // 돌아올 때는 달린다: 달린 20 분 × 1.5 = 30 분.
    let version = f.version().await.0;
    let mut run = go("gate", version, "b");
    run.mode = Some(MoveMode::Run);
    f.act(run).await.unwrap();
    f.time.advance_seconds(300);
    f.settle().await;
    let total = f
        .store
        .run(|state| state.character.passives.walking_minutes())
        .await
        .unwrap();
    assert_eq!(total, 60);
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    let walking = snap
        .character
        .passives
        .iter()
        .find(|p| p.id == "walking")
        .unwrap();
    assert_eq!(walking.level, 1);
    assert_eq!(walking.phrase, passive_phrase("walking", 1));
    // 카운터·다음 단계 값은 스냅샷에 없다 (거친 문구만).
    let json = serde_json::to_value(walking).unwrap();
    let mut keys: Vec<&String> = json.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["id", "level", "phrase"]);
}

#[tokio::test]
async fn walking_back_and_forth_all_day_stops_at_the_daily_cap_and_announces_the_level() {
    let f = fixture();
    f.set_encounter(false).await;
    let mut version = 1;
    // 게임 하루(시작 8시 40분) 안에 숲과 문을 오가는 왕복 (한 번 30분). 14 시간 = 28 회를 걸어도 하루 상한 12 시간 = 720 분이다.
    for trip in 0..28 {
        let target = if trip % 2 == 0 {
            "north_forest"
        } else {
            "gate"
        };
        f.act(go(target, version, &format!("k{trip}")))
            .await
            .unwrap();
        f.time.advance_seconds(300);
        f.settle().await;
        version = f.version().await.0;
    }
    let minutes = f
        .store
        .run(|state| {
            (
                state.character.passives.walking_minutes(),
                state.events.since(EventSeq(0)),
            )
        })
        .await
        .unwrap();
    assert_eq!(minutes.0, 720, "하루 상한 12시간");
    assert!(minutes.1.iter().any(|event| matches!(
        &event.body,
        EventBody::PassiveLevelUp { passive, level } if passive == "walking" && *level == 2
    )));
}

#[test]
fn being_hit_in_a_battle_raises_toughness_and_a_level_up_is_announced() {
    let mut state = world("orc_scout");
    state.character.equipment.weapon = Some(ItemId::new("worn_sword"));
    state.character.passives.toughness_hits = 39;
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    assert!(state.character.passives.toughness_hits >= 40);
    let rows = passive_progress(&state.character);
    assert!(
        rows.iter()
            .any(|row| row.id == "toughness" && row.level >= 2)
    );
    assert!(state.events.since(EventSeq(0)).iter().any(|event| matches!(
        &event.body,
        EventBody::PassiveLevelUp { passive, .. } if passive == "toughness"
    )));
}
