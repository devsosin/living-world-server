//! 사건 시작: 조건(세력 상태·지역)에서 제안을 만들고 밀도 상한·시작 지역 보호·쿨다운으로 걸러낸다.
//! 같은 입력과 같은 난수 상태면 같은 계획이다 (우연 사건은 템플릿마다 난수를 정확히 두 번 쓴다).

use std::ops::RangeInclusive;

use living_world_domain::event::{EventTemplate, SPAWNABLE_TEMPLATES, WorldEvent, template};
use living_world_domain::faction::Faction;
use living_world_domain::ids::{FactionId, RegionId};
use living_world_domain::map::Region;
use living_world_domain::territory::Territory;
use living_world_domain::time::GameTime;

use super::constants::{
    AMBIENT_CHANCE, MAX_ACTIVE_EVENTS, MAX_ACTIVE_PER_REGION, ORC_FACTION, PROTECTED_DANGER_MAX,
    TEMPLATE_COOLDOWN_HOURS,
};
use crate::chief::{FOOD_PER_TROOP_LOW, TEMPERAMENTS, Temperament};
use crate::random::RandomSource;

const SECONDS_PER_HOUR: u64 = 3600;
/// 몬스터 급증이 시작하는 최소 위험도 (경비병이 없을 때).
const SURGE_MIN_DANGER: u8 = 3;
/// 길 위 부상자가 나오는 위험도 범위.
const TRAVELLER_DANGER: RangeInclusive<u8> = 2..=3;

/// 사건을 시작할지 보는 월드 요약.
#[derive(Debug, Clone, Copy)]
pub struct SpawnContext<'a> {
    pub now: GameTime,
    pub regions: &'a [Region],
    pub territories: &'a [Territory],
    pub factions: &'a [Faction],
    /// 진행 중인 사건과 최근 끝난 사건 (쿨다운 판정용).
    pub events: &'a [WorldEvent],
}

/// 시작할 사건 한 건의 계획.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventPlan {
    pub template: &'static EventTemplate,
    pub region: RegionId,
    pub factions: Vec<FactionId>,
}

/// 시작을 막은 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnDenied {
    /// 동시에 열린 사건이 상한이다.
    TooManyActive,
    /// 그 지역에 이미 사건이 있다.
    RegionBusy,
    /// 저레벨 시작 지역이라 적대 사건을 시작하지 않는다.
    ProtectedRegion,
    /// 같은 템플릿이 열려 있거나 얼마 전에 끝났다.
    Cooldown,
}

/// 계획 `planned` 까지 합쳐 `template` 을 `region` 에서 시작할 수 있는지 본다.
///
/// # Errors
/// 밀도 상한, 지역 점유, 시작 지역 보호, 쿨다운.
pub fn can_start(
    ctx: &SpawnContext<'_>,
    planned: &[EventPlan],
    template: &EventTemplate,
    region: &RegionId,
) -> Result<(), SpawnDenied> {
    let open = ctx.events.iter().filter(|event| !event.state.is_terminal());
    let open_count = open.clone().count() + planned.len();
    if open_count >= MAX_ACTIVE_EVENTS {
        return Err(SpawnDenied::TooManyActive);
    }
    let in_region = open.filter(|event| &event.region == region).count()
        + planned.iter().filter(|plan| &plan.region == region).count();
    if in_region >= MAX_ACTIVE_PER_REGION {
        return Err(SpawnDenied::RegionBusy);
    }
    let protected = ctx
        .regions
        .iter()
        .find(|known| &known.id == region)
        .is_some_and(|known| known.danger <= PROTECTED_DANGER_MAX);
    if template.hostile && protected {
        return Err(SpawnDenied::ProtectedRegion);
    }
    let cooldown = TEMPLATE_COOLDOWN_HOURS * SECONDS_PER_HOUR;
    let cooling = ctx.events.iter().any(|event| {
        event.template.0 == template.id
            && match event.closed_at {
                None => !event.state.is_terminal(),
                Some(closed) => ctx.now.seconds_since(closed) < cooldown,
            }
    }) || planned.iter().any(|plan| plan.template.id == template.id);
    if cooling {
        return Err(SpawnDenied::Cooldown);
    }
    Ok(())
}

/// 지금 시작할 사건 계획. 템플릿 순서(`SPAWNABLE_TEMPLATES`)대로 조건을 보고, 통과한 것만 상한 안에서 담는다.
pub fn plan(ctx: &SpawnContext<'_>, rng: &mut dyn RandomSource) -> Vec<EventPlan> {
    let mut planned: Vec<EventPlan> = Vec::new();
    for id in SPAWNABLE_TEMPLATES {
        let Some(template) = template(id) else {
            continue;
        };
        let Some((region, factions)) = trigger(ctx, template, rng) else {
            continue;
        };
        if can_start(ctx, &planned, template, &region).is_ok() {
            planned.push(EventPlan {
                template,
                region,
                factions,
            });
        }
    }
    planned
}

/// 템플릿의 시작 조건이 맞으면 (지역, 참여 세력).
fn trigger(
    ctx: &SpawnContext<'_>,
    template: &EventTemplate,
    rng: &mut dyn RandomSource,
) -> Option<(RegionId, Vec<FactionId>)> {
    match template.id {
        "orc_food_shortage" => {
            let orcs = ctx.factions.iter().find(|f| f.id.0 == ORC_FACTION)?;
            if !short_of_food(orcs) {
                return None;
            }
            let own = || ctx.territories.iter().filter(|t| t.controller == orcs.id);
            let home = own().find(|t| t.contested).or_else(|| own().next())?;
            Some((home.region.clone(), vec![orcs.id.clone()]))
        }
        "scout_patrol" => {
            let border = ctx.territories.iter().find(|t| t.contested)?;
            Some((border.region.clone(), vec![border.controller.clone()]))
        }
        "monster_surge" => {
            let wild = ctx.territories.iter().find(|t| {
                t.garrison == 0 && danger(ctx, &t.region).is_some_and(|d| d >= SURGE_MIN_DANGER)
            })?;
            Some((wild.region.clone(), vec![wild.controller.clone()]))
        }
        "supply_shortage" => {
            let hungry = ctx
                .factions
                .iter()
                .find(|f| f.id.0 != ORC_FACTION && short_of_food(f))?;
            let home = ctx.territories.iter().find(|t| t.controller == hungry.id)?;
            Some((home.region.clone(), vec![hungry.id.clone()]))
        }
        "trade_route_closed" => ambient(rng, ctx, |t| {
            TEMPERAMENTS
                .iter()
                .any(|(id, kind)| *kind == Temperament::Trader && *id == t.controller.0)
        }),
        "wounded_traveler" => ambient(rng, ctx, |t| {
            danger(ctx, &t.region).is_some_and(|d| TRAVELLER_DANGER.contains(&d))
        }),
        _ => None,
    }
}

/// 우연 사건: 난수 두 개(성공 여부, 지역 고르기)를 늘 쓰고, 후보 영토 중에서 고른다.
fn ambient(
    rng: &mut dyn RandomSource,
    ctx: &SpawnContext<'_>,
    eligible: impl Fn(&Territory) -> bool,
) -> Option<(RegionId, Vec<FactionId>)> {
    let happens = rng.next_unit() < AMBIENT_CHANCE;
    let pick = rng.next_unit();
    let places: Vec<&Territory> = ctx.territories.iter().filter(|t| eligible(t)).collect();
    if !happens || places.is_empty() {
        return None;
    }
    let place = places[((pick * places.len() as f64) as usize).min(places.len() - 1)];
    Some((place.region.clone(), vec![place.controller.clone()]))
}

fn short_of_food(faction: &Faction) -> bool {
    faction.resources.food < faction.resources.troops.saturating_mul(FOOD_PER_TROOP_LOW)
}

fn danger(ctx: &SpawnContext<'_>, region: &RegionId) -> Option<u8> {
    ctx.regions
        .iter()
        .find(|known| &known.id == region)
        .map(|known| known.danger)
}
