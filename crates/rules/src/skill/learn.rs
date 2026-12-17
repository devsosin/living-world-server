//! 발견만 한 스킬의 익힘 판정 (D-074·D-080). 조건 유형마다 핸들러 하나가 `condition_met` 의 `match` 에 있다
//! (새 유형을 빠뜨리면 컴파일 오류). 순수 계산이며 난수를 쓰지 않는다.

use living_world_domain::attributes::Attributes;
use living_world_domain::character::{Character, LearnCondition, Skill, StatKind};
use living_world_domain::ids::RegionId;

/// 전투 하나가 끝난 뒤의 판정 재료. 서버가 확정한 값만 담는다.
#[derive(Debug, Clone)]
pub struct LearnContext<'a> {
    /// 이 스킬을 적이 이번 전투에서 쓴 횟수 (0 이면 쓰지 않았다).
    pub enemy_uses: u32,
    /// 플레이어가 쓰러지지 않고 전투를 끝냈다.
    pub survived: bool,
    /// 플레이어 쪽이 이겼다.
    pub won: bool,
    /// 이 스킬을 쓴 적이 쓰러졌다.
    pub user_defeated: bool,
    /// 전투 중 가장 낮았던 HP 비율(퍼센트).
    pub lowest_hp_percent: u32,
    /// 전투가 끝난 곳의 지역.
    pub region: Option<&'a RegionId>,
    /// 장비를 반영한 능력치.
    pub stats: Attributes,
}

/// 조건을 모두 평가해 카운터를 쌓고, 하나라도 채웠으면 `true` (any-of, D-080 A).
/// 카운터는 하나가 먼저 채워져도 모두 갱신한다.
pub fn learn_met(character: &mut Character, skill: &Skill, context: &LearnContext<'_>) -> bool {
    let Some(learn) = &skill.learn else {
        return false;
    };
    let mut met = false;
    for (index, condition) in learn.conditions.iter().enumerate() {
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        met |= condition_met(character, skill, index, condition, context);
    }
    met
}

/// 조건 유형별 핸들러.
fn condition_met(
    character: &mut Character,
    skill: &Skill,
    index: u32,
    condition: &LearnCondition,
    context: &LearnContext<'_>,
) -> bool {
    match condition {
        LearnCondition::SurvivedSkill { times } => {
            let add = if context.survived {
                context.enemy_uses
            } else {
                0
            };
            counted(character, skill, index, add, *times)
        }
        LearnCondition::DefeatUser { times } => {
            let add = u32::from(context.won && context.user_defeated);
            counted(character, skill, index, add, *times)
        }
        LearnCondition::NearDeath { hp_percent } => {
            context.enemy_uses > 0 && context.survived && context.lowest_hp_percent <= *hp_percent
        }
        LearnCondition::RelatedMastery {
            skill: other,
            level,
        } => character
            .mastery_of(other)
            .is_some_and(|mastery| mastery >= *level),
        LearnCondition::StatAtLeast { stat, min } => stat_value(&context.stats, *stat) >= *min,
        LearnCondition::StatBaseAtLeast { stat, min } => {
            character.stat_totals(character.level).get(*stat) >= *min
        }
        LearnCondition::PassiveAtLeast { passive, level } => character
            .passive_level(passive)
            .is_some_and(|current| current >= *level),
        LearnCondition::InRegion { region } => context.region == Some(region),
    }
}

/// 카운터를 `add` 만큼 올리고 목표 횟수에 닿았는지 본다.
fn counted(character: &mut Character, skill: &Skill, index: u32, add: u32, times: u32) -> bool {
    let count = if add > 0 {
        character.bump_learn_counter(&skill.id, index, add)
    } else {
        character
            .learn_counters
            .iter()
            .find(|c| c.skill == skill.id && c.index == index)
            .map_or(0, |c| c.count)
    };
    count >= times
}

fn stat_value(stats: &Attributes, stat: StatKind) -> u32 {
    match stat {
        StatKind::MaxHp => stats.max_hp,
        StatKind::MaxMp => stats.max_mp,
        StatKind::Attack => stats.attack,
        StatKind::Defense => stats.defense,
        StatKind::Accuracy => stats.accuracy,
        StatKind::Evasion => stats.evasion,
    }
}
