use living_world_domain::monster::PackRange;
use living_world_domain::roamer::RoamerSize;
use living_world_domain::stats::Stats;

use super::*;

const WOLF: Stats = stats(40, 9);
const WOLF_PACK: PackRange = PackRange {
    min: 2,
    max: 3,
    cap: 8,
};
/// 레벨 1 모험가.
const PLAYER: Stats = stats(70, 8);

const fn stats(max_hp: u32, attack: u32) -> Stats {
    Stats {
        max_hp,
        max_mp: 0,
        attack,
        defense: 0,
        accuracy: 0,
        evasion: 0,
    }
}

fn size(allies: &[Stats], danger: u8, pick: PackPick) -> u32 {
    group_size(&GroupInput {
        foe: WOLF,
        pack: Some(WOLF_PACK),
        allies,
        danger,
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
