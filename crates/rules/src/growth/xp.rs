//! 경험치 분배·레벨 상한·레벨 업.

use living_world_domain::attributes::Attributes;
use living_world_domain::character::{MAX_LEVEL, exp_for_level, level_for_exp};
use living_world_domain::monster::{MonsterSpecies, VariantTraitDef};
use living_world_domain::unit::{Unit, UnitKind, unlocked_skill_ids};

use super::constants::{
    MONSTER_XP_PERCENT, PARTY_XP_BASE_PERCENT, PARTY_XP_MAX_PERCENT, PARTY_XP_STEP_PERMILLE,
};
use crate::army::refresh_sheet_stats;
use crate::variant::variant_stats;

/// 한 번의 경험치 지급 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XpGain {
    /// 실제로 쌓인 경험치 (상한에 막힌 만큼은 빠진다).
    pub received: u64,
    /// 상한 때문에 일부 또는 전부를 받지 못했다.
    pub capped: bool,
    pub level_from: u32,
    pub level_to: u32,
    /// 지급 뒤 누적 경험치.
    pub xp: u64,
    /// 레벨이 올랐을 때만 변경 후 능력치.
    pub new_stats: Option<Attributes>,
    /// 이번 지급으로 새로 해금된 고유 스킬 ID.
    pub new_skills: Vec<String>,
}

/// 참가 몬스터 한 마리의 몫: 플레이어가 받는 경험치의 50% (소수 버림).
pub fn monster_xp_share(player_xp: u64) -> u64 {
    player_xp * MONSTER_XP_PERCENT / 100
}

/// 파티 규모(`sharers` = 플레이어 + 출전한 포획 몬스터)에 따른 경험치 배수 (%): 50% 에서 시작해 한 명마다 12.5%p, 상한 150% (D-055).
pub fn party_xp_percent(sharers: u64) -> u64 {
    let extra = sharers.max(1) - 1;
    (PARTY_XP_BASE_PERCENT + extra * PARTY_XP_STEP_PERMILLE / 10).min(PARTY_XP_MAX_PERCENT)
}

/// 총량에 파티 규모 배수를 곱한 뒤 균등 분할한 플레이어 한 몫 (소수 버림, 총량이 있으면 최소 1).
pub fn party_xp_share(total: u64, sharers: u64) -> u64 {
    xp_split(total * party_xp_percent(sharers) / 100, sharers).max(u64::from(total > 0))
}

/// 전투 경험치 총량을 몫을 받을 수 있는 출전자(플레이어와 포획 몬스터)에게 균등 분할한 한 몫 (D-053): 소수 버림,
/// 총량이 있으면 최소 1. 혼자(1명 이하)면 총량 그대로다.
pub fn xp_split(total: u64, sharers: u64) -> u64 {
    if sharers <= 1 {
        return total;
    }
    (total / sharers).max(u64::from(total > 0))
}

/// 승리 전투에서 끝까지 남았는가. 호출자는 전투 시작 때 출전 명단(부상·사기 20 미만 불참 제외)에 있던
/// 유닛만 넘긴다. 패배·도주 전투나 쓰러진 유닛은 받지 않는다.
pub fn is_xp_eligible(victory: bool, hp_at_end: u32) -> bool {
    victory && hp_at_end > 0
}

/// 몬스터 레벨 상한: 플레이어의 현재 레벨 (최대 `MAX_LEVEL`).
pub fn level_cap(player_level: u32) -> u32 {
    player_level.clamp(1, MAX_LEVEL)
}

/// 레벨 상한에서 쌓을 수 있는 최대 누적 경험치: 상한 다음 레벨의 시작 직전.
/// 최고 레벨은 그 레벨의 시작 값이다.
pub fn xp_ceiling(cap: u32) -> u64 {
    if cap >= MAX_LEVEL {
        exp_for_level(MAX_LEVEL)
    } else {
        exp_for_level(cap + 1) - 1
    }
}

/// 유닛에게 경험치를 지급한다. 상한을 넘는 몫은 사라진다. 레벨이 오르면 능력치를 다시 계산하고(스탯 시트가 있으면
/// 스탯 합계에서 식으로, 없으면 종 성장표로 — 그래서 시트 없는 유닛은 `species` 가 필요하다) 최대 HP 가 늘어난 만큼 현재 HP 도 늘린다 (전부 회복은 아니다).
/// 같은 입력이면 같은 결과다.
pub fn grant_xp(
    unit: &mut Unit,
    species: Option<&MonsterSpecies>,
    traits: &[VariantTraitDef],
    amount: u64,
    cap: u32,
) -> XpGain {
    let cap = cap.clamp(1, MAX_LEVEL);
    let xp_before = unit.growth.xp_or_default();
    let level_from = unit.growth.level_or_default();
    let xp = xp_before
        .saturating_add(amount)
        .min(xp_ceiling(cap))
        .max(xp_before);
    let level_to = level_for_exp(xp).max(level_from);
    unit.growth.xp = Some(xp);
    unit.growth.level = Some(level_to);
    let mut new_stats = None;
    let mut new_skills = Vec::new();
    if level_to > level_from {
        new_stats = refresh_stats(unit, species, traits);
        new_skills = unlock_skills(unit);
    }
    XpGain {
        received: xp - xp_before,
        capped: xp - xp_before < amount,
        level_from,
        level_to,
        xp,
        new_stats,
        new_skills,
    }
}

/// 레벨이 오른 뒤 능력치 캐시를 다시 채운다 (최대 HP 가 늘어난 만큼 현재 HP 도 늘린다). 스탯 시트가 있으면 시트에서,
/// 없으면 종 성장표에서 구한다. 둘 다 없으면 바꾸지 않는다.
fn refresh_stats(
    unit: &mut Unit,
    species: Option<&MonsterSpecies>,
    traits: &[VariantTraitDef],
) -> Option<Attributes> {
    if let Some(stats) = refresh_sheet_stats(unit, traits) {
        return Some(stats);
    }
    let stats = variant_stats(
        species?,
        unit.growth.level_or_default(),
        unit.growth.variant.as_ref(),
        traits,
    );
    let hp_gain = stats.max_hp.saturating_sub(unit.stats.max_hp);
    unit.stats = stats;
    unit.hp = unit.hp.saturating_add(hp_gain).min(stats.max_hp);
    Some(stats)
}

/// 현재 레벨까지 해금되는 종 고유 스킬 중 아직 없는 것을 유닛에 더하고 새로 더한 ID 를 돌려준다.
fn unlock_skills(unit: &mut Unit) -> Vec<String> {
    let UnitKind::CapturedMonster { species } = &unit.kind else {
        return Vec::new();
    };
    let level = unit.growth.level_or_default();
    let fresh: Vec<String> = unlocked_skill_ids(&species.0, level)
        .into_iter()
        .filter(|id| !unit.growth.skills.iter().any(|known| known == id))
        .map(str::to_owned)
        .collect();
    unit.growth.skills.extend(fresh.iter().cloned());
    fresh
}
