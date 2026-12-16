//! 주요 NPC (SRV-167·171): 스냅샷 `npcs_here` 는 지금 장소의 NPC 를 ID 순으로 싣고, 이동 중이거나 전투 중이면 비우거나 `can_talk` 을 끈다.

use living_world_domain::ids::LocationId;
use living_world_domain::time::Position;
use living_world_protocol::{BattleId, NpcHere};

use super::fixture::fixture;
use crate::world::usecase::snapshot;

async fn here(fx: &super::fixture::Fixture) -> Vec<NpcHere> {
    snapshot(&fx.store, fx.clock.clone())
        .await
        .unwrap()
        .npcs_here
}

#[tokio::test]
async fn the_gate_lists_its_three_npcs_in_id_order_and_can_talk() {
    let fx = fixture();
    let npcs = here(&fx).await;
    let ids: Vec<_> = npcs.iter().map(|npc| npc.npc_id.0.as_str()).collect();
    assert_eq!(ids, ["class_instructor", "gate_captain", "gate_innkeeper"]);
    assert!(npcs.iter().all(|npc| npc.can_talk));
    // 같은 장소를 다시 읽어도 같다.
    assert_eq!(here(&fx).await, npcs);
}

#[tokio::test]
async fn a_place_without_npcs_or_a_moving_character_sees_none() {
    let fx = fixture();
    fx.store
        .run(|state| {
            state.character.position = Position::AtNode {
                location: LocationId::new("north_forest"),
            };
        })
        .await
        .unwrap();
    assert!(here(&fx).await.is_empty());
}

#[tokio::test]
async fn npcs_are_listed_but_cannot_be_talked_to_during_a_battle() {
    let fx = fixture();
    fx.store
        .run(|state| state.battle = Some(BattleId(1)))
        .await
        .unwrap();
    let npcs = here(&fx).await;
    assert_eq!(npcs.len(), 3);
    assert!(npcs.iter().all(|npc| !npc.can_talk));
}
