//! 위험 가산이 조우 확률을 올린다 (SRV-41, open-questions 101): 불안정한 영토(점령 직후)나 활성 적대 사건이 있는 지역은
//! 같은 길·같은 난수 시드에서도 더 자주 조우한다. 시드 목록이 같으므로 결과는 결정론이다.

use living_world_rules::random::SeededRandom;

use super::fixture::{Fixture, fixture, go};
use crate::world::types::WorldState;

const TEN_MINUTES: u64 = 100;
const SEEDS: u64 = 300;

/// 위험도 1(10%) 길의 첫 10분 판정에서 `bonus` 가 `apply` 로 걸린 월드가 조우하는 시드 수.
async fn encounters(apply: impl Fn(&mut WorldState) + Clone + Send + 'static) -> u64 {
    let mut count = 0;
    for seed in 0..SEEDS {
        let f = fixture();
        f.set_route(1, 30).await;
        let apply = apply.clone();
        f.store
            .run(move |state| {
                state.rng = SeededRandom::new(seed);
                apply(state);
            })
            .await
            .unwrap();
        count += u64::from(stops_at_first_check(&f).await);
    }
    count
}

async fn stops_at_first_check(f: &Fixture) -> bool {
    let version = f.version().await.0;
    f.act(go("north_forest", version, "a")).await.unwrap();
    f.time.advance_seconds(TEN_MINUTES);
    f.settle().await;
    f.kinds().await.contains(&"encounter")
}

#[tokio::test]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
async fn unstable_territory_raises_the_encounter_rate() {
    let calm = encounters(|_| {}).await;
    let shaky = encounters(|state| {
        for territory in &mut state.politics.territories {
            territory.stability = 30;
        }
    })
    .await;
    // 10% → 20%: 기대치 30 → 60 건. 넉넉한 마진으로 "눈에 띄게 늘었다"만 본다.
    assert!(shaky * 10 > calm * 15, "calm={calm} shaky={shaky}");
}

#[tokio::test]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
async fn an_active_hostile_event_raises_the_encounter_rate() {
    use living_world_domain::event::template;
    use living_world_domain::ids::RegionId;
    use living_world_domain::time::GameTime;

    use crate::world::faction::lifecycle::start as start_event;
    let calm = encounters(|_| {}).await;
    let hostile = encounters(|state| {
        // 길이 지나는 두 지역 모두에 적대 사건(위험 가산 1·2)을 연다.
        for (n, region) in ["arden_kingdom", "north_woods"].into_iter().enumerate() {
            let template = template(if n == 0 {
                "orc_guard_attack"
            } else {
                "orc_border_pressure"
            });
            start_event(
                state,
                template.unwrap(),
                RegionId::new(region),
                Vec::new(),
                None,
                0,
                GameTime(super::fixture::START),
            );
        }
    })
    .await;
    assert!(hostile * 10 > calm * 15, "calm={calm} hostile={hostile}");
}
