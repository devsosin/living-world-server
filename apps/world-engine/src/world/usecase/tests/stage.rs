//! 수련 단계의 창 (design/35, D-153 A): 스냅샷 `training_window` 와 레벨이 구간을 넘을 때의 `training_window_closed`.

use living_world_domain::character::exp_for_level;
use living_world_domain::ids::LocationId;
use living_world_domain::time::Position;
use living_world_protocol::{EventBody, EventSeq, TrainingWindowCloseReason};

use super::fixture::fixture;
use super::monsters::with_wolf;
use super::outcome::fight;
use crate::world::usecase::outcome::apply;
use crate::world::usecase::snapshot;

async fn window(f: &super::fixture::Fixture) -> (bool, u32, u32, u8) {
    let view = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    let window = view.character.training_window.unwrap();
    assert_eq!(window.stage_id, "kingdom");
    (
        window.open,
        window.level_range.min,
        window.level_range.max,
        window.hidden_tier,
    )
}

#[tokio::test]
async fn the_window_is_open_at_the_gate_and_shut_elsewhere_or_past_the_band() {
    let f = fixture();
    let set = |level: u32, place: &'static str| {
        f.store.run(move |state| {
            state.character.level = level;
            state.character.position = Position::AtNode {
                location: LocationId::new(place),
            };
        })
    };
    set(5, "gate").await.unwrap();
    assert_eq!(window(&f).await, (true, 1, 20, 0));
    set(20, "gate").await.unwrap();
    assert!(window(&f).await.0);
    set(21, "gate").await.unwrap();
    assert!(!window(&f).await.0);
    set(5, "arden_farm").await.unwrap();
    assert!(!window(&f).await.0);
    set(5, "gate").await.unwrap();
    assert!(
        window(&f).await.0,
        "구간 안이면 나갔다 돌아와도 다시 열린다"
    );
}

#[tokio::test]
async fn crossing_the_level_band_says_so_once() {
    let mut state = with_wolf(1_000_000);
    state.character.exp = exp_for_level(20);
    state.character.level = 20;
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    assert!(state.character.level > 20);
    let closed: Vec<_> = state
        .events
        .since(EventSeq(0))
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::TrainingWindowClosed { stage_id, reason } => {
                Some((stage_id.clone(), *reason))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        closed,
        [("kingdom".to_owned(), TrainingWindowCloseReason::Level)]
    );
}

#[tokio::test]
async fn a_level_up_inside_the_band_does_not_close_the_window() {
    let mut state = with_wolf(1460);
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    assert!(state.character.level <= 20);
    assert!(
        state
            .events
            .since(EventSeq(0))
            .iter()
            .all(|e| !matches!(e.body, EventBody::TrainingWindowClosed { .. }))
    );
}
