//! 변이 굴림: `해시(월드 시드, 개체 키, 용도)` 로만 정한다. 전투 난수 상태를 쓰지 않고 같은 입력이면 늘 같은 값이다.

use living_world_domain::monster::{
    MonsterSpecies, Rarity, StatRolls, TraitInfo, Variant, VariantTitleDef, VariantTraitDef,
};

use super::constants::{
    LEGENDARY_BELOW, RARE_BELOW, RARITY_SPAN, STAT_ROLL_SPREAD, TRAIT_COUNT, UNCOMMON_BELOW,
};
use super::effect::describe;

const MIX_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const MIX_KEY: u64 = 0xBF58_476D_1CE4_E5B9;
const MIX_FINAL: u64 = 0x94D0_49BB_1331_11EB;

/// `해시(월드 시드, 개체 키, 용도)`: 용도 문자열마다 독립인 64비트 값 (FNV-1a 로 용도를 섞고 splitmix64 로 마무리).
pub fn hash(world_seed: u64, key: u64, purpose: &str) -> u64 {
    let tag = purpose
        .bytes()
        .fold(0xCBF2_9CE4_8422_2325_u64, |acc, byte| {
            (acc ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3)
        });
    let mut z = world_seed.wrapping_mul(MIX_SEED)
        ^ key.wrapping_add(1).wrapping_mul(MIX_KEY)
        ^ tag.wrapping_mul(MIX_FINAL);
    z = (z ^ (z >> 30)).wrapping_mul(MIX_KEY);
    z = (z ^ (z >> 27)).wrapping_mul(MIX_FINAL);
    z ^ (z >> 31)
}

/// 희귀 등급 굴림 (일반이면 `None`).
pub fn roll_rarity(world_seed: u64, key: u64) -> Option<Rarity> {
    let roll = hash(world_seed, key, "rarity") % RARITY_SPAN;
    match roll {
        r if r < LEGENDARY_BELOW => Some(Rarity::Legendary),
        r if r < RARE_BELOW => Some(Rarity::Rare),
        r if r < UNCOMMON_BELOW => Some(Rarity::Uncommon),
        _ => None,
    }
}

/// 능력치 편차 5종 (각각 −8~+8, 균등).
pub fn roll_stat_rolls(world_seed: u64, key: u64) -> StatRolls {
    let span = u64::try_from(i16::from(STAT_ROLL_SPREAD) * 2 + 1).unwrap_or(1);
    let roll = |purpose: &str| {
        let value = i64::try_from(hash(world_seed, key, purpose) % span).unwrap_or(0);
        i8::try_from(value - i64::from(STAT_ROLL_SPREAD)).unwrap_or(0)
    };
    StatRolls {
        max_hp: roll("stat_max_hp"),
        attack: roll("stat_attack"),
        defense: roll("stat_defense"),
        accuracy: roll("stat_accuracy"),
        evasion: roll("stat_evasion"),
    }
}

/// 개체 하나의 변이를 굴린다. 종에 특성 행이 하나도 없으면(보스 등) 등급은 일반이다.
/// 특성은 종 목록(ID 순)에서 해시로 중복 없이 고르고, 칭호는 첫 특성의 수식어 + 종 이름이다.
pub fn roll_variant(
    world_seed: u64,
    key: u64,
    species: &MonsterSpecies,
    titles: &[VariantTitleDef],
    traits: &[VariantTraitDef],
) -> Variant {
    let mut pool: Vec<&VariantTraitDef> = traits
        .iter()
        .filter(|def| def.species == species.id)
        .collect();
    pool.sort_by(|a, b| a.id.cmp(&b.id));
    let rarity = roll_rarity(world_seed, key).filter(|_| !pool.is_empty());
    let mut picked: Vec<&VariantTraitDef> = Vec::new();
    if let Some(rarity) = rarity {
        let wanted = TRAIT_COUNT[rarity_index(rarity)].min(pool.len());
        for slot in 0..wanted {
            let purpose = format!("trait_{slot}");
            let index =
                usize::try_from(hash(world_seed, key, &purpose) % pool.len() as u64).unwrap_or(0);
            picked.push(pool.remove(index));
        }
    }
    let title = picked.first().map(|first| {
        let modifier = titles
            .iter()
            .find(|title| title.id == first.id)
            .map_or(first.name.as_str(), |title| title.name.as_str());
        format!("{modifier} {}", species.name)
    });
    Variant {
        rarity,
        title,
        traits: picked
            .into_iter()
            .map(|def| TraitInfo {
                id: def.id.clone(),
                name: def.name.clone(),
                description: describe(def, rarity),
            })
            .collect(),
        stat_rolls: Some(roll_stat_rolls(world_seed, key)),
    }
}

/// 등급 → 배열 인덱스 (특이 0, 희귀 1, 전설 2).
pub(super) fn rarity_index(rarity: Rarity) -> usize {
    match rarity {
        Rarity::Uncommon => 0,
        Rarity::Rare => 1,
        Rarity::Legendary => 2,
    }
}

/// 배회 무리의 `index` 번째 개체의 변이 키 (V3-A): 배회 개체 번호와 세대(`generation`: 직전에 쓰러져 되살아난 시각, 처음엔 0)와
/// 자리 번호에서 정한다. 같은 무리는 접촉 전(주변 힌트)과 후(전투)에 같은 개체이고, 쓰러졌다 되살아난 무리는 새 개체다.
pub fn roamer_member_key(roamer: u32, generation: u64, index: u32) -> u64 {
    hash(
        u64::from(roamer) | (u64::from(index) << 32),
        generation,
        "roamer_member",
    )
}
