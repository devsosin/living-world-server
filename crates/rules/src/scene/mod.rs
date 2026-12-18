//! 장면 그림 이름 고르기 (design/30 1절): 상황 키에 맞는 표 행을 찾고, 후보 중 하나를
//! `해시(월드 시드, 장소 id, 게임 일, 용도)` 로 고른다. 난수 상태를 쓰지 않아 같은 곳·같은 날엔 같은 그림이다. 순수 계산이다.

use living_world_domain::map::Terrain;
use living_world_domain::time::DayPhase;
use living_world_domain::world::{SceneDepth, SceneRule, SceneUse};

use crate::variant::hash;

/// 그림을 고를 상황 키. 값이 없는 조건(`None`)은 그 조건을 요구하는 행과 맞지 않는다.
#[derive(Debug, Clone, Copy)]
pub struct SceneSituation<'a> {
    pub usage: SceneUse,
    /// 장소 종류 또는 주변 항목 종류 (snake_case 이름).
    pub kind: Option<&'a str>,
    pub terrain: Option<Terrain>,
    pub region: Option<&'a str>,
    pub period: Option<DayPhase>,
    pub depth: Option<SceneDepth>,
}

/// 상황에 맞는 행의 후보 중 하나. 맞는 행이 없으면 `None` (클라이언트가 지금처럼 종류·지형으로 고른다).
///
/// `place` 는 해시 키다 (장소 ID, 주변 항목 ID 등. 노드 밖이면 빈 문자열), `day` 는 게임 일(0 부터).
pub fn pick_art<'a>(
    rules: &'a [SceneRule],
    situation: &SceneSituation<'_>,
    world_seed: u64,
    place: &str,
    day: u64,
) -> Option<&'a str> {
    let rule = best_rule(rules, situation)?;
    let seed = hash(world_seed, day, situation.usage.as_str());
    let index = hash(seed, 0, place) % u64::try_from(rule.art.len()).ok()?;
    rule.art
        .get(usize::try_from(index).ok()?)
        .map(String::as_str)
}

/// 맞는 행 중 우선순위가 가장 높고, 같으면 조건이 많은 행. 그래도 같으면 표에서 앞선(ID 순) 행.
fn best_rule<'a>(rules: &'a [SceneRule], situation: &SceneSituation<'_>) -> Option<&'a SceneRule> {
    rules
        .iter()
        .filter(|rule| matches(rule, situation))
        .reduce(|best, rule| {
            if (rule.priority, rule.specificity()) > (best.priority, best.specificity()) {
                rule
            } else {
                best
            }
        })
}

fn matches(rule: &SceneRule, situation: &SceneSituation<'_>) -> bool {
    rule.usage == situation.usage
        && agrees(rule.kind.as_deref(), situation.kind)
        && agrees(rule.terrain, situation.terrain)
        && agrees(rule.region.as_deref(), situation.region)
        && agrees(rule.period, situation.period)
        && agrees(rule.depth, situation.depth)
}

/// 행이 조건을 걸었으면 상황이 같은 값을 가져야 한다.
fn agrees<T: PartialEq>(wanted: Option<T>, actual: Option<T>) -> bool {
    wanted.is_none_or(|wanted| actual == Some(wanted))
}

#[cfg(test)]
mod tests;
