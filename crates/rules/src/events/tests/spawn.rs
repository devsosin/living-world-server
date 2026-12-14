use std::slice::from_ref;

use living_world_domain::event::{EventState, WorldEvent, template};
use living_world_domain::world::static_world;

use super::*;
use crate::random::SeededRandom;

fn plan_with(events: &[WorldEvent], now: u64, seed: u64) -> Vec<EventPlan> {
    let world = static_world().unwrap();
    let ctx = SpawnContext {
        now: GameTime(now),
        regions: &world.map.regions,
        territories: &world.territories,
        factions: &world.factions,
        events,
    };
    plan(&ctx, &mut SeededRandom::new(seed))
}

#[test]
fn starting_world_opens_the_orc_shortage_and_a_surge_but_not_two_events_in_one_region() {
    let planned = plan_with(&[], 0, 1);
    let ids: Vec<_> = planned.iter().map(|p| p.template.id).collect();
    assert_eq!(&ids[..2], ["orc_food_shortage", "monster_surge"]);
    // 회색 협곡은 식량난이 차지해 정찰 요청(scout_patrol)은 시작하지 않는다.
    assert!(!ids.contains(&"scout_patrol"));
    assert!(planned.len() <= MAX_ACTIVE_EVENTS);
}

#[test]
fn same_seed_same_plan() {
    assert_eq!(plan_with(&[], 0, 7), plan_with(&[], 0, 7));
}

#[test]
fn density_cap_blocks_more_events() {
    let world = static_world().unwrap();
    let busy: Vec<_> = ["north_woods", "east_trade_region", "south_marsh"]
        .into_iter()
        .map(|region| {
            let mut e = event("wounded_traveler", 0);
            e.region = RegionId::new(region);
            e
        })
        .collect();
    let ctx = SpawnContext {
        now: GameTime(0),
        regions: &world.map.regions,
        territories: &world.territories,
        factions: &world.factions,
        events: &busy,
    };
    let t = template("supply_shortage").unwrap();
    assert_eq!(
        can_start(&ctx, &[], t, &RegionId::new("arden_kingdom")),
        Err(SpawnDenied::TooManyActive)
    );
}

#[test]
fn start_region_is_protected_from_hostile_events() {
    let world = static_world().unwrap();
    let ctx = SpawnContext {
        now: GameTime(0),
        regions: &world.map.regions,
        territories: &world.territories,
        factions: &world.factions,
        events: &[],
    };
    let region = RegionId::new("arden_kingdom");
    let hostile = template("monster_surge").unwrap();
    let friendly = template("supply_shortage").unwrap();
    assert_eq!(
        can_start(&ctx, &[], hostile, &region),
        Err(SpawnDenied::ProtectedRegion)
    );
    assert_eq!(can_start(&ctx, &[], friendly, &region), Ok(()));
}

#[test]
fn finished_template_cools_down_then_may_start_again() {
    let mut done = event("orc_food_shortage", 0);
    done.state = EventState::Expired;
    done.closed_at = Some(GameTime(100));
    let early = plan_with(from_ref(&done), 100 + HOUR, 1);
    assert!(early.iter().all(|p| p.template.id != "orc_food_shortage"));
    let later = plan_with(from_ref(&done), 100 + 25 * HOUR, 1);
    assert!(later.iter().any(|p| p.template.id == "orc_food_shortage"));
}
