use living_world_domain::attributes::Attributes;
use living_world_domain::map::{GameMap, MapPoint};
use living_world_domain::monster::PackRange;
use living_world_domain::roamer::RoamerSize;
use living_world_domain::world::static_world;

use super::*;

const WOLF: Attributes = stats(40, 9);
const WOLF_PACK: PackRange = PackRange {
    min: 2,
    max: 3,
    cap: 8,
};
/// 레벨 1 모험가.
const PLAYER: Attributes = stats(70, 8);

const fn stats(max_hp: u32, attack: u32) -> Attributes {
    Attributes {
        max_hp,
        max_mp: 0,
        attack,
        defense: 0,
        accuracy: 0,
        evasion: 0,
    }
}

fn size(allies: &[Attributes], danger: u8, pick: PackPick) -> u32 {
    group_size(&GroupInput {
        foe: WOLF,
        pack: Some(WOLF_PACK),
        allies,
        danger,
        depth: DepthTier::Edge,
        pick,
    })
}

#[test]
fn a_weak_solo_player_meets_a_single_foe_whatever_the_pack_floor_says() {
    for danger in 1..=5 {
        for roll in [0.0, 0.5, 0.99] {
            assert_eq!(size(&[PLAYER], danger, PackPick::Roll(roll)), 1);
        }
    }
}

#[test]
fn a_solo_player_is_held_to_what_the_player_can_afford() {
    // 전력 1400 (레벨 4): 감당은 늑대 1마리 (늑대 2마리 전력 720 의 2배가 1440).
    let level_four = stats(100, 14);
    assert_eq!(size(&[level_four], 1, PackPick::Roll(0.99)), 1);
    // 전력 1760 (레벨 5): 2마리까지, 무리 최대가 3 이어도 3마리는 아니다.
    let level_five = stats(110, 16);
    assert_eq!(size(&[level_five], 1, PackPick::Roll(0.0)), 2);
    assert_eq!(size(&[level_five], 1, PackPick::Roll(0.99)), 2);
}

#[test]
fn a_bigger_army_meets_more_foes_up_to_the_species_cap() {
    let army = |n: usize| vec![stats(60, 12); n];
    let counts: Vec<u32> = [1, 3, 6, 12]
        .iter()
        .map(|n| size(&army(*n), 1, PackPick::Roll(0.0)))
        .collect();
    assert!(
        counts.windows(2).all(|pair| pair[0] <= pair[1]),
        "{counts:?}"
    );
    assert_eq!(*counts.last().unwrap(), 8);
}

#[test]
fn group_size_never_exceeds_the_caps() {
    let huge = vec![stats(500, 100); 12];
    assert_eq!(size(&huge, 5, PackPick::Roll(0.5)), WOLF_PACK.cap);
    let unbounded = group_size(&GroupInput {
        foe: WOLF,
        pack: Some(PackRange {
            min: 1,
            max: 1,
            cap: 99,
        }),
        allies: &huge,
        danger: 5,
        depth: DepthTier::Edge,
        pick: PackPick::Roll(0.5),
    });
    assert_eq!(unbounded, ABSOLUTE_GROUP_CAP);
}

#[test]
fn higher_danger_never_means_fewer_foes() {
    let army = vec![stats(60, 12); 6];
    let counts: Vec<u32> = (1..=5)
        .map(|danger| size(&army, danger, PackPick::Roll(0.0)))
        .collect();
    assert!(
        counts.windows(2).all(|pair| pair[0] <= pair[1]),
        "{counts:?}"
    );
    assert!(counts[4] > counts[0], "{counts:?}");
}

#[test]
fn a_species_without_a_pack_comes_alone_at_any_army_size() {
    let huge = vec![stats(500, 100); 12];
    let count = group_size(&GroupInput {
        foe: WOLF,
        pack: None,
        allies: &huge,
        danger: 5,
        depth: DepthTier::Edge,
        pick: PackPick::Roll(0.5),
    });
    assert_eq!(count, 1);
}

#[test]
fn a_roamer_size_picks_the_pack_floor_middle_or_ceiling() {
    // 적 전력 40, 플레이어 쪽 320: 감당 4(320÷80), 비례 3(320×40%÷40). 무리 범위 3~5 안에서 규모가 고른다.
    let strong = vec![stats(80, 4)];
    let foe = stats(10, 4);
    let pick = |size| {
        super::group_size(&GroupInput {
            foe,
            pack: Some(PackRange {
                min: 3,
                max: 5,
                cap: 5,
            }),
            allies: &strong,
            danger: 1,
            depth: DepthTier::Edge,
            pick: PackPick::Size(size),
        })
    };
    assert_eq!(pick(RoamerSize::One), 3);
    assert_eq!(pick(RoamerSize::Few), 4);
    // 다수여도 감당 수(4)를 넘지 않는다.
    assert_eq!(pick(RoamerSize::Many), 4);
}

#[test]
fn no_allies_still_gives_one_foe() {
    assert_eq!(size(&[], 1, PackPick::Roll(0.9)), 1);
}

fn map() -> GameMap {
    static_world().unwrap().map
}

fn tier(x: f64, y: f64) -> DepthTier {
    depth_at(&map(), MapPoint { x, y })
}

#[test]
fn depth_grows_with_distance_from_settlements() {
    // 성문(30,70) 10km 북쪽 숲 입구는 가장자리, 망루(24,53)는 중간, 숲 깊숙이(30,40)는 깊음.
    assert_eq!(tier(30.0, 62.0), DepthTier::Edge);
    assert_eq!(tier(30.0, 60.0), DepthTier::Edge);
    assert_eq!(tier(24.0, 53.0), DepthTier::Mid);
    assert_eq!(tier(30.0, 40.0), DepthTier::Deep);
    assert_eq!(tier(10.0, 5.0), DepthTier::Deep);
}

#[test]
fn a_stronghold_makes_its_surroundings_the_core() {
    // 붉은엄니 야영지(62,18) 반경 6km (D-075 로 옮겼다). 길목 고개(54,24)·협곡(42,36)은 정착지에서 멀어 깊음이다.
    assert_eq!(tier(62.0, 18.0), DepthTier::Core);
    assert_eq!(tier(58.0, 18.0), DepthTier::Core);
    assert_eq!(tier(62.0, 23.0), DepthTier::Core);
    assert_eq!(tier(54.0, 24.0), DepthTier::Deep);
    assert_eq!(tier(42.0, 36.0), DepthTier::Deep);
    // 옛 야영지 자리(34,52)는 이제 성문에서 18 km 의 중간이다.
    assert_eq!(tier(34.0, 52.0), DepthTier::Mid);
}

#[test]
fn the_trade_road_between_settlements_stays_mild() {
    assert_eq!(tier(40.0, 66.0), DepthTier::Edge);
}

#[test]
fn deeper_tiers_never_mean_fewer_foes_or_less_reward() {
    let army = vec![stats(60, 12); 6];
    let counts: Vec<u32> = [
        DepthTier::Edge,
        DepthTier::Mid,
        DepthTier::Deep,
        DepthTier::Core,
    ]
    .iter()
    .map(|depth| {
        group_size(&GroupInput {
            foe: WOLF,
            pack: Some(WOLF_PACK),
            allies: &army,
            danger: 2,
            depth: *depth,
            pick: PackPick::Roll(0.5),
        })
    })
    .collect();
    assert!(
        counts.windows(2).all(|pair| pair[0] <= pair[1]),
        "{counts:?}"
    );
    assert!(counts[3] > counts[0], "{counts:?}");
    assert!(scaled_reward(30, DepthTier::Core, false) > scaled_reward(30, DepthTier::Edge, false));
    assert_eq!(scaled_reward(30, DepthTier::Deep, true), 90);
}

#[test]
fn a_solo_player_is_capped_to_the_solo_ratio_at_any_depth() {
    // 전력 1760 (레벨 5 혼자): 비율 40% 에서 늑대 1.95마리 → 1, 감당 수로 2.
    let level_five = stats(110, 16);
    for depth in [DepthTier::Edge, DepthTier::Core] {
        let count = group_size(&GroupInput {
            foe: WOLF,
            pack: Some(WOLF_PACK),
            allies: &[level_five],
            danger: 5,
            depth,
            pick: PackPick::Roll(0.99),
        });
        assert_eq!(count, 2, "{depth:?}");
    }
}

#[test]
fn tier_indexes_roundtrip() {
    for index in 0..4 {
        assert_eq!(DepthTier::from_index(index).index(), index);
    }
    assert_eq!(DepthTier::from_index(9), DepthTier::Edge);
}

mod backdrop {
    use living_world_domain::ids::{LocationId, RegionId};
    use living_world_domain::map::{
        BattleTerrain, GameMap, Location, LocationKind, MapPoint, Terrain, TerrainGrid,
    };

    use super::super::battle_terrain;

    fn map(cells: &[(u32, u32, Terrain)], road_at: Option<MapPoint>) -> GameMap {
        let mut terrain = TerrainGrid::plain();
        for &(x, y, kind) in cells {
            terrain.set(x, y, kind);
        }
        let locations = road_at
            .map(|point| Location {
                id: LocationId::new("road"),
                name: "교역로".to_owned(),
                region: RegionId::new("r"),
                kind: LocationKind::TradeRoad,
                danger: 1,
                encounter_table: None,
                point,
            })
            .into_iter()
            .collect();
        GameMap {
            regions: Vec::new(),
            locations,
            routes: Vec::new(),
            terrain,
        }
    }

    fn at(x: f64, y: f64) -> MapPoint {
        MapPoint { x, y }
    }

    #[test]
    fn plain_cell_terrains_map_one_to_one() {
        let map = map(
            &[
                (10, 10, Terrain::Forest),
                (20, 20, Terrain::Hills),
                (30, 30, Terrain::Mountains),
                (40, 40, Terrain::Swamp),
            ],
            None,
        );
        let pick = |x, y| battle_terrain(&map, at(x, y), false);
        assert_eq!(pick(10.5, 10.5), Some(BattleTerrain::Forest));
        assert_eq!(pick(20.5, 20.5), Some(BattleTerrain::Hills));
        assert_eq!(pick(30.5, 30.5), Some(BattleTerrain::Mountains));
        assert_eq!(pick(40.5, 40.5), Some(BattleTerrain::Swamp));
        assert_eq!(pick(50.5, 50.5), Some(BattleTerrain::Plain));
    }

    #[test]
    fn land_beside_water_is_waterside_but_hills_keep_their_look() {
        let map = map(
            &[
                (10, 10, Terrain::Water),
                (11, 10, Terrain::Forest),
                (10, 11, Terrain::Hills),
            ],
            None,
        );
        let pick = |x, y| battle_terrain(&map, at(x, y), false);
        assert_eq!(pick(10.5, 10.5), Some(BattleTerrain::Waterside));
        assert_eq!(pick(9.5, 10.5), Some(BattleTerrain::Waterside));
        assert_eq!(pick(11.5, 10.5), Some(BattleTerrain::Waterside));
        assert_eq!(pick(10.5, 11.5), Some(BattleTerrain::Hills));
    }

    #[test]
    fn dungeon_and_trade_road_beat_the_cell_terrain() {
        let map = map(&[(10, 10, Terrain::Forest)], Some(at(11.0, 10.5)));
        assert_eq!(
            battle_terrain(&map, at(10.5, 10.5), false),
            Some(BattleTerrain::TradeRoad)
        );
        assert_eq!(
            battle_terrain(&map, at(10.5, 10.5), true),
            Some(BattleTerrain::Dungeon)
        );
        assert_eq!(
            battle_terrain(&map, at(60.5, 60.5), false),
            Some(BattleTerrain::Plain)
        );
    }

    #[test]
    fn point_outside_the_grid_has_no_terrain() {
        let map = map(&[], None);
        assert_eq!(battle_terrain(&map, at(-1.0, 5.0), false), None);
        assert_eq!(
            battle_terrain(&map, at(-1.0, 5.0), true),
            Some(BattleTerrain::Dungeon)
        );
    }
}
