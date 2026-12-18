//! 개체 변이 (D-045 B): 전투 생성·보상·포획 이전·재시작 재구성·주변 힌트의 근거.

use living_world_domain::EntityId;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::monster::{MonsterSpecies, Variant};
use living_world_domain::roamer::RoamerKind;
use living_world_domain::time::GameTime;
use living_world_protocol::{BattleId as WireBattleId, Encounter};
use living_world_rules::battle::Side;
use living_world_rules::encounter::{DepthTier, scaled_reward};
use living_world_rules::variant::{resolve_effects, scaled_xp, variant_stats};

use super::outcome::{fight, sturdy, tame_log};
use crate::world::repository::builtin_state;
use crate::world::types::WorldState;
use crate::world::usecase::engage::setup::{prepare, rebuild};
use crate::world::usecase::engage::variants::{foe, roamer_lead};
use crate::world::usecase::outcome::apply;
use crate::world::usecase::snapshot::CatalogDelivery;

const FIRST_ID: u64 = 1_000_001;

/// 변이 정의를 그대로 둔 월드 (정산 시험이 쓰는 `world()` 는 변이를 끈다). 상대는 쉽게 쓰러지고 잘 붙잡힌다.
pub(super) fn variant_world(species: &str, id: u64) -> WorldState {
    let mut state = builtin_state().unwrap();
    for def in &mut state.catalog.species {
        def.stats.max_hp = 20;
        def.base_capture_rate = 0.95;
        def.capture_resistance = 0.0;
        def.skills.clear();
        def.leader_skills.clear();
    }
    meet(&mut state, species, id, 1);
    state
}

pub(super) fn meet(state: &mut WorldState, species: &str, id: u64, count: u32) {
    state.encounter = Some(Encounter {
        id: EntityId(id),
        species: MonsterSpeciesId::new(species),
        name: species.to_owned(),
        tameable: true,
        count,
        depth: 0,
        level: 1,
    });
}

fn species_of(state: &WorldState, id: &str) -> MonsterSpecies {
    state
        .catalog
        .species(&MonsterSpeciesId::new(id))
        .unwrap()
        .clone()
}

/// 조건에 맞는 첫 적 번호부터의 변이를 찾는다 (결정론이라 늘 같은 번호다).
fn find_id(state: &WorldState, species: &str, wanted: impl Fn(&Variant) -> bool) -> u64 {
    let sp = species_of(state, species);
    (FIRST_ID..FIRST_ID + 400_000)
        .find(|id| foe(state, EntityId(*id), 0, &sp, false).is_some_and(|v| wanted(&v)))
        .expect("표본 안에 있다")
}

#[test]
fn the_same_world_and_foe_always_roll_the_same_variant_even_after_a_rebuild() {
    let mut state = variant_world("wolf", FIRST_ID);
    meet(&mut state, "wolf", FIRST_ID, 3);
    let first = prepare(&mut state).unwrap().setup;
    assert_eq!(first.unit_variants.len(), 3);
    // 재시작으로 끊긴 전투를 저장된 ID·시드로 다시 만들어도 같은 변이와 능력치다.
    state.battle = Some(WireBattleId(state.last_battle));
    let rebuilt = rebuild(&state).unwrap();
    assert_eq!(rebuilt.unit_variants, first.unit_variants);
    assert_eq!(rebuilt.participants, first.participants);
    // 다른 월드 시드는 다른 개체를 낳는다.
    let mut other = variant_world("wolf", FIRST_ID);
    other.world_seed ^= 0xABCD;
    meet(&mut other, "wolf", FIRST_ID, 3);
    assert_ne!(
        prepare(&mut other).unwrap().setup.unit_variants,
        first.unit_variants
    );
}

#[test]
fn foe_stats_follow_the_deviation_and_traits_and_bosses_have_no_variant() {
    let state = variant_world("wolf", FIRST_ID);
    let sp = species_of(&state, "wolf");
    let id = find_id(&state, "wolf", |v| v.rarity.is_some());
    let mut state = variant_world("wolf", id);
    let setup = prepare(&mut state).unwrap().setup;
    let (_, variant) = &setup.unit_variants[0];
    let hostile = setup
        .participants
        .iter()
        .find(|p| p.side == Side::Hostile)
        .unwrap();
    assert_eq!(
        hostile.stats,
        variant_stats(&sp, 1, Some(variant), &state.catalog.variant_traits)
    );
    // 던전 보스 방의 우두머리처럼 `boss` 면 변이가 없다.
    assert!(foe(&state, EntityId(id), 0, &sp, true).is_none());
}

#[test]
fn rarity_scales_the_experience_reward_and_scout_captains_pay_more_gold() {
    let state = variant_world("orc_scout", FIRST_ID);
    let id = find_id(&state, "orc_scout", |v| {
        v.traits.iter().any(|t| t.id == "scout_captain")
    });
    let mut state = variant_world("orc_scout", id);
    let setup = prepare(&mut state).unwrap().setup;
    let (_, variant) = &setup.unit_variants[0];
    let effects = resolve_effects(variant, &state.catalog.variant_traits);
    assert!(effects.drop_gold_percent >= 30);
    let species = species_of(&state, "orc_scout");
    let hostile = setup
        .participants
        .iter()
        .find(|p| p.side == Side::Hostile)
        .unwrap();
    let tier = DepthTier::Edge;
    let exp = u32::try_from(species.exp_reward).unwrap();
    assert_eq!(
        hostile.bounty.experience,
        scaled_reward(scaled_xp(exp, variant.rarity), tier, false)
    );
    assert!(hostile.bounty.experience > scaled_reward(exp, tier, false));
    assert_eq!(
        hostile.bounty.gold,
        effects.gold(scaled_reward(species.gold_reward, tier, false))
    );
    assert!(hostile.bounty.gold > scaled_reward(species.gold_reward, tier, false));
}

#[test]
fn a_captured_notable_foe_keeps_its_variant_in_the_army_and_in_the_pending_list() {
    let probe = variant_world("wolf", FIRST_ID);
    let id = find_id(&probe, "wolf", |v| v.rarity.is_some());
    let mut state = variant_world("wolf", id);
    sturdy(&mut state);
    let before = foe(&state, EntityId(id), 0, &species_of(&state, "wolf"), false).unwrap();
    let report = fight(&mut state, &tame_log(id));
    assert_eq!(report.state.tamed().len(), 1);
    assert_eq!(report.state.tamed()[0].variant.as_ref(), Some(&before));
    apply(&mut state, &report);
    let unit = state.army.get(EntityId(id)).expect("부대에 편입");
    assert_eq!(unit.growth.variant.as_ref(), Some(&before));
    let sp = species_of(&state, "wolf");
    assert_eq!(
        unit.stats,
        variant_stats(&sp, 1, Some(&before), &state.catalog.variant_traits)
    );
    assert!(unit.growth.variant.as_ref().unwrap().is_notable());
    // 부대가 가득 차면 보류 목록에서도 같은 변이다.
    let mut full = variant_world("wolf", id);
    sturdy(&mut full);
    while full
        .army
        .try_add(super::outcome::soldier(
            900 + full.army.units().len() as u64,
        ))
        .is_ok()
    {}
    let report = fight(&mut full, &tame_log(id));
    apply(&mut full, &report);
    let held = full.pending.get(EntityId(id)).expect("보류");
    assert_eq!(held.growth.variant.as_ref(), Some(&before));
}

#[test]
fn a_roaming_group_hint_matches_the_lead_foe_met_after_contact() {
    let mut state = variant_world("wolf", FIRST_ID);
    let roamer = state
        .roamers
        .iter()
        .find(|r| r.kind == RoamerKind::MonsterGroup && r.species.is_some())
        .cloned()
        .expect("몬스터 무리가 있다");
    let species = roamer.species.clone().unwrap();
    // 접촉 전: 대표 개체의 변이 (주변 힌트의 근거).
    let hinted = roamer_lead(&state, &roamer).unwrap();
    // 접촉 뒤: 조우 번호와 무관하게 같은 개체가 0번 자리에 선다.
    state.contact = Some(roamer.id);
    meet(&mut state, &species.0, 4_242_424, 2);
    let setup = prepare(&mut state).unwrap().setup;
    assert_eq!(setup.unit_variants[0].1, hinted);
    // 쓰러졌다 되살아난 무리는 새 개체다.
    let mut revived = variant_world("wolf", FIRST_ID);
    for r in &mut revived.roamers {
        if r.id == roamer.id {
            r.respawn_at = Some(GameTime(12_345));
        }
    }
    assert_eq!(roamer_lead(&revived, &roamer).unwrap(), hinted);
    let after = revived.roamers.iter().find(|r| r.id == roamer.id).unwrap();
    assert_ne!(roamer_lead(&revived, after).unwrap(), hinted);
}

#[test]
fn a_catalog_without_variant_rows_makes_every_foe_normal() {
    let mut state = variant_world("wolf", FIRST_ID);
    state.catalog.variant_traits.clear();
    state.catalog.variant_titles.clear();
    let setup = prepare(&mut state).unwrap().setup;
    assert!(setup.unit_variants.is_empty() && setup.unit_traits.is_empty());
}

#[test]
fn the_nearby_hint_is_only_a_flag_for_near_monster_groups_with_a_notable_lead() {
    use living_world_domain::map::Bearing;
    use living_world_domain::roamer::{Attitude, Tier};
    use living_world_rules::perception::{SightKind, Sighting, Subject};

    use crate::world::usecase::nearby::notable;

    let state = variant_world("wolf", FIRST_ID);
    let sighting = |id, tier| Sighting {
        subject: Subject::Roamer(id),
        kind: SightKind::Roamer(RoamerKind::MonsterGroup),
        tier,
        label: "무리".into(),
        size: None,
        attitude: Attitude::Hostile,
        bearing: Bearing::N,
        distance_km: 1.0,
        trend: None,
    };
    let groups: Vec<_> = state
        .roamers
        .iter()
        .filter(|r| r.kind == RoamerKind::MonsterGroup && r.species.is_some())
        .collect();
    assert!(!groups.is_empty());
    for roamer in groups {
        let expected = roamer_lead(&state, roamer).is_some_and(|v| v.is_notable());
        // 가까운 항목만 힌트를 가진다. 먼 곳·흔적에는 없다.
        assert_eq!(
            notable(&state, &sighting(roamer.id, Tier::Near)),
            expected.then_some(true)
        );
        assert_eq!(notable(&state, &sighting(roamer.id, Tier::Far)), None);
        assert_eq!(notable(&state, &sighting(roamer.id, Tier::Sign)), None);
    }
    // 변이 정의가 없는 카탈로그는 힌트가 없다.
    let mut plain = variant_world("wolf", FIRST_ID);
    plain.catalog.variant_traits.clear();
    assert!(
        plain
            .roamers
            .iter()
            .all(|r| notable(&plain, &sighting(r.id, Tier::Near)).is_none())
    );
}

#[test]
fn the_battle_start_info_and_the_snapshot_catalog_carry_variants_and_traits() {
    use living_world_protocol::BattleStartInfo;
    use living_world_rules::battle::start_battle;

    let probe = variant_world("wolf", FIRST_ID);
    let id = find_id(&probe, "wolf", |v| v.rarity.is_some());
    let mut state = variant_world("wolf", id);
    let setup = prepare(&mut state).unwrap().setup;
    let battle = start_battle(setup).unwrap();
    let info = BattleStartInfo::from(&battle);
    let foe = info.units.iter().find(|u| u.id.0 == id).unwrap();
    let variant = foe.variant.as_ref().expect("적 몬스터도 변이를 싣는다");
    assert!(variant.is_notable() && variant.title.is_some() && !variant.traits.is_empty());
    // 플레이어에는 변이가 없다.
    assert!(
        info.units
            .iter()
            .filter(|u| u.is_player)
            .all(|u| u.variant.is_none())
    );
    // 스냅샷 카탈로그에 종별 특성 정의가 실린다.
    let defs = super::super::snapshot::catalog_view(&state, CatalogDelivery::Inline).unit_traits;
    assert_eq!(defs.len(), state.catalog.variant_traits.len());
    assert!(
        defs.iter()
            .any(|d| d.id == "one_eyed" && d.species.0 == "wolf")
    );
}
