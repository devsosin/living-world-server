//! 포획 몬스터 정산 (design/26): 승리 경험치 분배·레벨 업·스킬 해금, 유대감 증감.
//! 전투 ID 당 한 번이다 — 경험치 분배는 보상 장부가 낸 승리 정산에 묶이고, 유닛마다
//! `unit_xp_gained` → `unit_level_up` → `unit_skill_unlocked` → `bond_changed` 순서로 이벤트를 남긴다.

use living_world_domain::EntityId;
use living_world_domain::unit::UnitKind;
use living_world_protocol::{BondReason, EventBody};
use living_world_rules::battle::{Combatant, Side};
use living_world_rules::bond::{BondEvent, apply_bond_event};
use living_world_rules::growth::{grant_xp, is_xp_eligible, level_cap, monster_xp_share};

use super::super::emit::emit;
use super::super::josa::{attach, i_ga};
use crate::battle::BattleReport;
use crate::world::types::WorldState;

/// 아군 포획 몬스터마다 경험치·레벨·유대감을 정산한다. `player_xp` 는 이 전투에서 플레이어가 새로
/// 받은 경험치(승리 정산을 이번에 처음 냈을 때만 `Some`): 없으면 경험치와 승리 유대감은 없다.
/// 쓰러진(HP 0) 포획 몬스터의 유대감 하락은 결과와 상관없이 정산한다.
pub(super) fn settle(state: &mut WorldState, report: &BattleReport, player_xp: Option<u64>) {
    let cap = level_cap(state.character.level);
    for fighter in report.state.units.iter().filter(|unit| {
        unit.side == Side::Allied && !unit.is_player_character && !unit.is_withdrawn()
    }) {
        if !is_tamed(state, fighter.id) {
            continue;
        }
        match player_xp {
            Some(xp) if is_xp_eligible(true, fighter.hp) => {
                share(state, fighter, monster_xp_share(xp), cap);
                bond(state, fighter.id, BondEvent::BattleWon);
            }
            _ => {}
        }
        if fighter.hp == 0 {
            bond(state, fighter.id, BondEvent::Downed);
        }
    }
}

fn is_tamed(state: &WorldState, id: EntityId) -> bool {
    state
        .army
        .get(id)
        .is_some_and(|unit| matches!(unit.kind, UnitKind::CapturedMonster { .. }))
}

/// 한 마리에게 경험치 몫을 주고 이벤트(경험치 → 레벨 업 → 스킬 해금)를 남긴다.
fn share(state: &mut WorldState, fighter: &Combatant, amount: u64, cap: u32) {
    let Some(species) = state
        .army
        .get(fighter.id)
        .and_then(|unit| match &unit.kind {
            UnitKind::CapturedMonster { species } => state.catalog.species(species).cloned(),
            UnitKind::Mercenary | UnitKind::Soldier => None,
        })
    else {
        return;
    };
    let Some(unit) = state.army.get_mut(fighter.id) else {
        return;
    };
    let gain = grant_xp(unit, &species, amount, cap);
    let name = unit.name.clone();
    if gain.received > 0 || gain.capped {
        let text = if gain.received > 0 {
            format!("{} 경험치를 {} 얻었다.", attach(&name, i_ga), gain.received)
        } else {
            format!("레벨 상한에 닿아 {}의 경험치는 쌓이지 않았다.", name)
        };
        emit(
            state,
            text,
            EventBody::UnitXpGained {
                unit_id: fighter.id,
                amount: gain.received,
                xp: gain.xp,
                level: gain.level_to,
                capped: gain.capped,
            },
        );
    }
    let Some(stats) = gain.new_stats else {
        return;
    };
    emit(
        state,
        format!("{name}의 레벨이 올랐다. Lv.{}", gain.level_to),
        EventBody::UnitLevelUp {
            unit_id: fighter.id,
            from: gain.level_from,
            to: gain.level_to,
            stats,
            new_skills: gain.new_skills.clone(),
        },
    );
    for skill in gain.new_skills {
        emit(
            state,
            format!("{} 새 스킬을 익혔다.", attach(&name, i_ga)),
            EventBody::UnitSkillUnlocked {
                unit_id: fighter.id,
                skill,
            },
        );
    }
}

/// 유대감 사건을 반영하고 실제로 변했을 때만 `bond_changed` 를 남긴다.
fn bond(state: &mut WorldState, id: EntityId, event: BondEvent) {
    let Some(unit) = state.army.get_mut(id) else {
        return;
    };
    let name = unit.name.clone();
    let Some(change) = apply_bond_event(unit, event) else {
        return;
    };
    if change.delta == 0 {
        return;
    }
    let reason = match event {
        BondEvent::BattleWon => BondReason::BattleWon,
        BondEvent::Fed => BondReason::Fed,
        BondEvent::FeedAction => BondReason::FeedAction,
        BondEvent::Downed => BondReason::Downed,
        BondEvent::Starved => BondReason::Starved,
    };
    let text = if change.delta > 0 {
        format!("{name}의 유대감이 {} 올랐다.", change.delta)
    } else {
        format!("{name}의 유대감이 {} 내려갔다.", -change.delta)
    };
    emit(
        state,
        text,
        EventBody::BondChanged {
            unit_id: id,
            delta: change.delta,
            bond: change.bond,
            reason,
        },
    );
}
