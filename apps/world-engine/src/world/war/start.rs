//! 전쟁 시작: 국경전 사건이 활성이 되면 양측 병력을 편성해 `WarState` 를 만들고 첫 단계를 예약한다.

use living_world_domain::event::WorldEvent;
use living_world_domain::ids::{FactionId, RegionId};
use living_world_domain::map::{GameMap, LocationKind, Terrain};
use living_world_domain::time::GameTime;
use living_world_rules::war::{Squad, UnitClass, WarSide, WarState, muster};

use super::constants::{
    ATTACKER_COMMIT_PERCENT, ATTACKER_FIRST_SQUAD, ATTACKER_SPLIT, DEFENDER_COMMIT_PERCENT,
    DEFENDER_FIRST_SQUAD, DEFENDER_SPLIT, ESCALATION_COMMIT_PERCENT, GARRISON_SQUAD,
    MAX_COMMIT_PERCENT,
};
use super::state::{ActiveWar, WAR_PHASE_SECONDS};
use crate::world::faction::Politics;
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;

/// 국경전 사건에 전쟁을 붙인다: 공격측 = `factions[0]`, 방어측 = `factions[1]`. 양측이 없거나 세력을 못 찾으면
/// 전쟁 없이 두고, 사건은 기한에 휴전으로 끝난다. 투입한 병력은 세력 병력(방어측 경비병은 영토 주둔)에서 빠진다.
pub(in crate::world) fn start(state: &mut WorldState, event: &WorldEvent, now: GameTime) {
    let (Some(attacker), Some(defender)) = (event.factions.first(), event.factions.get(1)) else {
        return;
    };
    let terrain = terrain_of(&state.map, &event.region);
    let Some(war) = muster_war(
        &mut state.politics,
        attacker,
        defender,
        &event.region,
        terrain,
        event.escalation,
    ) else {
        return;
    };
    let next_due = GameTime(now.0 + WAR_PHASE_SECONDS);
    state.politics.wars.push(ActiveWar {
        event: event.id.clone(),
        war,
        next_due,
    });
    state.jobs.schedule(next_due, JobKind::WarStage);
}

/// 양측 병력을 세력에서 덜어 편성한다.
fn muster_war(
    politics: &mut Politics,
    attacker: &FactionId,
    defender: &FactionId,
    region: &RegionId,
    terrain: Terrain,
    escalation: u8,
) -> Option<WarState> {
    let attack_percent = (ATTACKER_COMMIT_PERCENT
        + u32::from(escalation) * ESCALATION_COMMIT_PERCENT)
        .min(MAX_COMMIT_PERCENT);
    let attack_squads = commit(
        politics,
        attacker,
        attack_percent,
        ATTACKER_FIRST_SQUAD,
        &ATTACKER_SPLIT,
    )?;
    let mut defend_squads = commit(
        politics,
        defender,
        DEFENDER_COMMIT_PERCENT,
        DEFENDER_FIRST_SQUAD,
        &DEFENDER_SPLIT,
    )?;
    if let Some(territory) = politics.territory_mut(region)
        && territory.garrison > 0
    {
        defend_squads.push(Squad::new(
            GARRISON_SQUAD,
            UnitClass::Infantry,
            territory.garrison,
        ));
        territory.garrison = 0;
    }
    Some(WarState::new(
        WarSide::new(attacker.clone(), attack_squads),
        WarSide::new(defender.clone(), defend_squads),
        terrain,
    ))
}

/// 세력 병력의 `percent`% 를 빼서 분대로 편성한다 (세력이 없으면 `None`).
fn commit(
    politics: &mut Politics,
    faction: &FactionId,
    percent: u32,
    first_squad: u32,
    split: &[(UnitClass, u32)],
) -> Option<Vec<Squad>> {
    let faction = politics.faction_mut(faction)?;
    let troops = faction.resources.troops * percent / 100;
    faction.resources.troops -= troops;
    Some(muster(first_squad, troops, split))
}

/// 방어측이 선 지형: 그 지역의 거점(없으면 첫 장소)이 놓인 칸의 지형, 못 찾으면 평지.
fn terrain_of(map: &GameMap, region: &RegionId) -> Terrain {
    let mut places = map.locations.iter().filter(|l| &l.region == region);
    let first = places.clone().find(|l| l.kind == LocationKind::Stronghold);
    first
        .or_else(|| places.next())
        .and_then(|place| map.terrain.terrain_at(place.point))
        .unwrap_or(Terrain::Plain)
}
