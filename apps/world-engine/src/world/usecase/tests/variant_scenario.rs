//! 개체 변이 시나리오 (SRV-117): 조우 힌트 → 전투(특성 효과) → 포획(확률 배수) → 부대 유닛이 변이를 이어받음 →
//! 경험치 배수 → 재시작 뒤 같은 값. 고정 시드라 두 번 돌려도 결과가 같다.

use living_world_domain::EntityId;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::map::Bearing;
use living_world_domain::monster::{Rarity, Variant};
use living_world_domain::roamer::{Attitude, RoamerKind, Tier};
use living_world_domain::unit::Army;
use living_world_rules::battle::Side;
use living_world_rules::encounter::{DepthTier, scaled_reward};
use living_world_rules::perception::{SightKind, Sighting, Subject};
use living_world_rules::variant::{resolve_effects, roll_rarity, scaled_xp, variant_stats};

use super::outcome::{fight, sturdy, tame_log};
use super::variants::{meet, variant_world};
use crate::world::types::WorldState;
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::engage::variants::roamer_lead;
use crate::world::usecase::nearby::notable;
use crate::world::usecase::outcome::apply;

/// 다음 시드를 돌려가며 `wanted` 등급의 대표 개체를 가진 늑대 무리가 있는 월드를 찾는다 (결정론이라 늘 같은 시드).
fn world_with_notable_pack(wanted: Rarity) -> (WorldState, u32) {
    for seed in 1..200_000u64 {
        let mut state = variant_world("wolf", 1_000_001);
        state.world_seed = seed;
        let found = state
            .roamers
            .iter()
            .filter(|r| r.kind == RoamerKind::MonsterGroup && r.species.is_some())
            .find(|r| {
                state
                    .catalog
                    .species(r.species.as_ref().unwrap())
                    .is_some_and(|s| s.id.0 == "wolf")
                    && roamer_lead(&state, r).is_some_and(|v| v.rarity == Some(wanted))
            })
            .map(|r| r.id.0);
        if let Some(id) = found {
            return (state, id);
        }
    }
    panic!("표본 안에 {wanted:?} 무리가 있다");
}

/// 한 판의 결과 요약 (두 번 돌려 같은지 본다).
fn scenario(wanted: Rarity) -> (Variant, Vec<(u32, u32)>, Army) {
    let (mut state, roamer_id) = world_with_notable_pack(wanted);
    let roamer = state
        .roamers
        .iter()
        .find(|r| r.id.0 == roamer_id)
        .unwrap()
        .clone();

    // 1. 조우 힌트: 가까운 항목에만 `notable` 이 서고, 등급은 알 수 없다.
    let sighting = |tier| Sighting {
        subject: Subject::Roamer(roamer.id),
        kind: SightKind::Roamer(RoamerKind::MonsterGroup),
        tier,
        label: "늑대 무리".into(),
        size: None,
        attitude: Attitude::Hostile,
        bearing: Bearing::N,
        distance_km: 1.0,
        trend: None,
    };
    assert_eq!(notable(&state, &sighting(Tier::Near)), Some(true));
    assert_eq!(notable(&state, &sighting(Tier::Far)), None);
    let hinted = roamer_lead(&state, &roamer).unwrap();
    assert_eq!(hinted.rarity, Some(wanted));

    // 2. 전투: 접촉한 무리의 0번 자리가 힌트의 그 개체이고 보상·능력치에 등급이 반영된다.
    state.contact = Some(roamer.id);
    meet(&mut state, "wolf", 5_000_001, 1);
    sturdy(&mut state);
    let setup = prepare(&mut state).unwrap().setup;
    state.locks.remove_battle(state.last_battle); // 설정만 읽고 전투는 시작하지 않는다
    let (lead_id, lead) = setup.unit_variants[0].clone();
    assert_eq!(lead, hinted);
    let wolf = state
        .catalog
        .species(&MonsterSpeciesId::new("wolf"))
        .unwrap()
        .clone();
    let foe = setup
        .participants
        .iter()
        .find(|p| p.side == Side::Hostile)
        .unwrap();
    assert_eq!(
        foe.stats,
        variant_stats(&wolf, 1, Some(&lead), &state.catalog.variant_traits)
    );
    let exp = u32::try_from(wolf.exp_reward).unwrap();
    assert_eq!(
        foe.bounty.experience,
        scaled_reward(scaled_xp(exp, lead.rarity), DepthTier::Edge, false)
    );
    let effects = resolve_effects(&lead, &state.catalog.variant_traits);
    assert_eq!(
        setup.unit_traits.iter().any(|(id, _)| *id == lead_id),
        !effects.is_empty()
    );

    // 3. 포획 → 이전: 부대 유닛이 같은 변이와 능력치를 이어받는다.
    let report = fight(&mut state, &tame_log(lead_id.0));
    assert_eq!(report.state.tamed().len(), 1);
    apply(&mut state, &report);
    let unit = state.army.get(EntityId(lead_id.0)).expect("편입");
    assert_eq!(unit.growth.variant.as_ref(), Some(&lead));
    assert_eq!(
        unit.stats,
        variant_stats(&wolf, 1, Some(&lead), &state.catalog.variant_traits)
    );

    // 4. 재시작: 저장본(JSON)으로 닫았다 열어도 변이·능력치가 같다.
    let saved = serde_json::to_string(&state.army).unwrap();
    let reopened: Army = serde_json::from_str(&saved).unwrap();
    assert_eq!(reopened, state.army);
    let kept = reopened.get(EntityId(lead_id.0)).unwrap();
    assert_eq!(kept.growth.variant.as_ref(), Some(&lead));

    let rolls = foe_rolls(&state);
    (lead, rolls, reopened)
}

/// 같은 월드 시드의 앞 개체들 (변이 굴림 요약).
fn foe_rolls(state: &WorldState) -> Vec<(u32, u32)> {
    (0..8u64)
        .map(|key| {
            let r = roll_rarity(state.world_seed, key);
            (u32::try_from(key).unwrap(), r.map_or(0, |r| r as u32 + 1))
        })
        .collect()
}

#[test]
fn hint_battle_capture_transfer_and_restart_hold_for_every_notable_tier() {
    for wanted in [Rarity::Uncommon, Rarity::Rare, Rarity::Legendary] {
        let (variant, _, army) = scenario(wanted);
        assert_eq!(variant.rarity, Some(wanted));
        assert_eq!(army.units().len(), 1);
    }
}

#[test]
fn the_same_seed_gives_the_same_scenario_twice() {
    let a = scenario(Rarity::Rare);
    let b = scenario(Rarity::Rare);
    assert_eq!(a, b);
}

#[test]
fn rarity_shares_stay_within_tolerance_for_a_large_sample() {
    let world = variant_world("wolf", 1_000_001);
    let samples = 300_000u64;
    let mut counts = [0u64; 4];
    for key in 0..samples {
        counts[roll_rarity(world.world_seed, key).map_or(0, |r| match r {
            Rarity::Uncommon => 1,
            Rarity::Rare => 2,
            Rarity::Legendary => 3,
        })] += 1;
    }
    let share = |n: u64| n as f64 / samples as f64;
    assert!((share(counts[1]) - 0.10).abs() < 0.01, "{counts:?}");
    assert!((share(counts[2]) - 0.02).abs() < 0.004, "{counts:?}");
    assert!((share(counts[3]) - 0.003).abs() < 0.0015, "{counts:?}");
    assert!((share(counts[0]) - 0.877).abs() < 0.01, "{counts:?}");
}
