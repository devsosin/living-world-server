//! 사건 종결이 세력·영토에 남기는 결과 (D-008: 위험도·경비병·통제권). 국경전 단계 전투(SRV-41)가 들어오기 전의 단순 손실을 쓴다.

use living_world_domain::event::{EventOutcome, WorldEvent, template};
use living_world_domain::faction::Diplomacy;
use living_world_domain::ids::{FactionId, RegionId};
use living_world_rules::events::ConflictResult;

use super::constants::{
    CONFLICT_LOSS_PERCENT, DEFENSE_STABILITY_GAIN, OCCUPIED_STABILITY, OCCUPIER_GARRISON_PERCENT,
    SETBACK_GARRISON_LOSS, SETBACK_STABILITY_LOSS,
};
use super::state::Politics;

/// 통제권이 넘어간 영토.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Shift {
    pub region: RegionId,
    pub from: FactionId,
    pub to: FactionId,
}

/// 종결된 사건의 결과를 반영하고, 통제권이 바뀌었으면 알려 준다.
pub(super) fn apply(
    politics: &mut Politics,
    event: &WorldEvent,
    outcome: EventOutcome,
    conflict: Option<ConflictResult>,
) -> Option<Shift> {
    if let Some(result) = conflict {
        return settle_conflict(politics, event, result);
    }
    let hostile = template(&event.template.0).is_some_and(|t| t.hostile);
    if hostile
        && outcome != EventOutcome::Success
        && let Some(territory) = politics.territory_mut(&event.region)
    {
        territory.shift_stability(-SETBACK_STABILITY_LOSS);
        territory.garrison = territory.garrison.saturating_sub(SETBACK_GARRISON_LOSS);
    }
    None
}

/// 국경전 결과: 방어 성공(안정도↑, 침공측 병력↓), 점령(통제권 이동), 휴전(긴장으로 되돌림). 양측이 병력을 잃는다.
fn settle_conflict(
    politics: &mut Politics,
    event: &WorldEvent,
    result: ConflictResult,
) -> Option<Shift> {
    let attacker = event.factions.first()?.clone();
    let defender = event.factions.get(1)?.clone();
    for id in [&attacker, &defender] {
        if let Some(faction) = politics.faction_mut(id) {
            let loss = faction.resources.troops * CONFLICT_LOSS_PERCENT / 100;
            faction.resources.troops -= loss;
        }
    }
    match result {
        ConflictResult::DefenseHeld => {
            if let Some(territory) = politics.territory_mut(&event.region) {
                territory.contested = false;
                territory.shift_stability(DEFENSE_STABILITY_GAIN);
            }
            None
        }
        ConflictResult::Truce => {
            politics.set_diplomacy(&attacker, &defender, Diplomacy::Tension);
            if let Some(territory) = politics.territory_mut(&event.region) {
                territory.contested = false;
            }
            None
        }
        ConflictResult::Occupied => {
            politics.set_diplomacy(&attacker, &defender, Diplomacy::War);
            let garrison = politics
                .faction(&attacker)
                .map_or(0, |f| f.resources.troops * OCCUPIER_GARRISON_PERCENT / 100);
            let territory = politics.territory_mut(&event.region)?;
            let from = territory.controller.clone();
            territory.transfer(attacker.clone());
            territory.garrison = garrison;
            territory.stability = OCCUPIED_STABILITY;
            Some(Shift {
                region: event.region.clone(),
                from,
                to: attacker,
            })
        }
    }
}
