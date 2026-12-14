//! 전쟁이 끝난 뒤의 반영 (D-008: 위험도·경비병·통제권): 생존 병력 복귀, 영토 통제·안정도, 외교.
//! 손실은 투입할 때 이미 세력 병력에서 빠져 있으므로 살아 돌아온 병력만 더한다 (병력 상한까지, 넘는 몫은 경비병이 된다: D-023).

use living_world_domain::event::WorldEvent;
use living_world_domain::faction::Diplomacy;
use living_world_domain::ids::{FactionId, RegionId};
use living_world_rules::war::{WarOutcome, WarSide, WarState};

use super::constants::{
    DEFENSE_STABILITY_GAIN, GARRISON_SQUAD, OCCUPIED_STABILITY, OCCUPIER_GARRISON_PERCENT,
};
use crate::world::faction::Politics;

/// 통제권이 넘어간 영토.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::world) struct Shift {
    pub region: RegionId,
    pub from: FactionId,
    pub to: FactionId,
}

/// 끝난 전쟁(`war`, 기록이 없던 옛 저장본이면 `None`)의 결과를 세력·영토에 반영하고, 통제권이 바뀌었으면 알려 준다.
/// 방어 성공: 안정도↑·경비병 복귀. 점령: 통제권 이동·안정도 `OCCUPIED_STABILITY`·생존 공격군의 일부가 경비병이 된다.
/// 휴전: 외교가 긴장으로 돌아간다. 어느 쪽이든 양측 생존 병력은 세력으로 돌아간다.
pub(super) fn apply(
    politics: &mut Politics,
    event: &WorldEvent,
    result: WarOutcome,
    war: Option<&WarState>,
) -> Option<Shift> {
    let attacker = event.factions.first()?.clone();
    let defender = event.factions.get(1)?.clone();
    let attacker_back = war.map_or(0, |w| survivors(&w.attacker, |_| true));
    let defender_back = war.map_or(0, |w| survivors(&w.defender, |id| id != GARRISON_SQUAD));
    let garrison_back = war.map_or(0, |w| survivors(&w.defender, |id| id == GARRISON_SQUAD));
    match result {
        WarOutcome::DefenseHeld => {
            send_back(politics, &attacker, attacker_back);
            send_back(politics, &defender, defender_back);
            let territory = politics.territory_mut(&event.region)?;
            territory.contested = false;
            territory.garrison += garrison_back;
            territory.shift_stability(DEFENSE_STABILITY_GAIN);
            None
        }
        WarOutcome::Truce => {
            send_back(politics, &attacker, attacker_back);
            send_back(politics, &defender, defender_back);
            politics.set_diplomacy(&attacker, &defender, Diplomacy::Tension);
            let territory = politics.territory_mut(&event.region)?;
            territory.contested = false;
            territory.garrison += garrison_back;
            None
        }
        WarOutcome::Occupied => {
            let garrison = attacker_back * OCCUPIER_GARRISON_PERCENT / 100;
            send_back(politics, &attacker, attacker_back - garrison);
            send_back(politics, &defender, defender_back + garrison_back);
            politics.set_diplomacy(&attacker, &defender, Diplomacy::War);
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

/// `keep` 가 고른 분대에 남은 병력 (전열에서 무너져 물러난 분대의 남은 병력도 살아 있다).
fn survivors(side: &WarSide, keep: impl Fn(u32) -> bool) -> u32 {
    side.squads
        .iter()
        .filter(|squad| keep(squad.id))
        .map(|squad| squad.troops)
        .sum()
}

/// 병력을 세력으로 돌려보낸다. 상한을 넘는 몫은 사라지지 않고 그 세력이 통제하는 영토 중 경비병이 가장 적은 곳의
/// 경비병이 된다 (D-023).
pub(super) fn send_back(politics: &mut Politics, faction_id: &FactionId, troops: u32) {
    let Some(faction) = politics.faction_mut(faction_id) else {
        return;
    };
    let overflow = troops - faction.recruit(troops);
    if overflow == 0 {
        return;
    }
    if let Some(territory) = politics
        .territories
        .iter_mut()
        .filter(|t| &t.controller == faction_id)
        .min_by_key(|t| t.garrison)
    {
        territory.garrison += overflow;
    }
}
