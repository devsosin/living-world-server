//! 포획 몬스터 정산 (design/26): 승리 경험치 분배·레벨 업·스킬 해금, 유대감 증감.
//! 전투 ID 당 한 번이다 — 경험치 분배는 보상 장부가 낸 승리 정산에 묶이고, 유닛마다
//! `unit_xp_gained` → `unit_level_up` → `unit_skill_unlocked` → `bond_changed` 순서로 이벤트를 남긴다.

use living_world_domain::EntityId;
use living_world_domain::unit::UnitKind;
use living_world_protocol::EventBody;
use living_world_rules::battle::{Combatant, Side};
use living_world_rules::bond::BondEvent;
use living_world_rules::growth::{grant_xp, is_xp_eligible, level_cap};

use super::super::bond;
use super::super::emit::emit;
use super::super::josa::{attach, i_ga};
use super::super::leadership;
use crate::battle::BattleReport;
use crate::world::types::WorldState;

/// 아군 포획 몬스터마다 경험치·레벨·유대감을 정산한다. `monster_xp` 는 이 전투에서 포획 몬스터 한 마리가 새로
/// 받을 경험치 몫(승리 정산을 이번에 처음 냈을 때만 `Some`, 일반 풀 몫 + 보스 풀 몫): 없으면 경험치와 승리 유대감은 없다.
/// 쓰러진(HP 0) 포획 몬스터의 유대감 하락은 결과와 상관없이 정산한다.
pub(super) fn settle(state: &mut WorldState, report: &BattleReport, monster_xp: Option<u64>) {
    let cap = level_cap(state.character.level);
    let fighters = report
        .state
        .units
        .iter()
        .filter(|unit| {
            unit.side == Side::Allied && !unit.is_player_character && !unit.is_withdrawn()
        })
        .count();
    // 통솔 효과는 이번 전투가 값을 바꾸기 전의 값으로 읽는다.
    let led = leadership::led(state, fighters);
    for fighter in report.state.units.iter().filter(|unit| {
        unit.side == Side::Allied && !unit.is_player_character && !unit.is_withdrawn()
    }) {
        let tamed = is_tamed(state, fighter.id);
        if !tamed && !has_sheet(state, fighter.id) {
            continue;
        }
        match monster_xp {
            Some(xp) if is_xp_eligible(true, fighter.hp) => {
                share(state, fighter, xp, cap);
                if tamed {
                    bond::apply_led(
                        state,
                        fighter.id,
                        BondEvent::BattleWon,
                        led,
                        report.state.battle_id.0,
                    );
                }
            }
            _ => {}
        }
        if tamed && fighter.hp == 0 {
            bond::apply(state, fighter.id, BondEvent::Downed);
        }
    }
}

/// 스탯 시트가 있는 용병·사병인가 (포획 몬스터와 같은 경험치·레벨 길을 탄다, 유대감은 없다).
fn has_sheet(state: &WorldState, id: EntityId) -> bool {
    state
        .army
        .get(id)
        .is_some_and(|unit| unit.sheet.is_active())
}

fn is_tamed(state: &WorldState, id: EntityId) -> bool {
    state
        .army
        .get(id)
        .is_some_and(|unit| matches!(unit.kind, UnitKind::CapturedMonster { .. }))
}

/// 한 마리에게 경험치 몫을 주고 이벤트(경험치 → 레벨 업 → 스킬 해금)를 남긴다.
fn share(state: &mut WorldState, fighter: &Combatant, amount: u64, cap: u32) {
    // 시트가 없는 포획 몬스터는 종 성장표가 필요하다. 시트가 있는 유닛은 종 없이 스탯에서 계산한다.
    let species = state
        .army
        .get(fighter.id)
        .and_then(|unit| match &unit.kind {
            UnitKind::CapturedMonster { species } => state.catalog.species(species).cloned(),
            UnitKind::Mercenary | UnitKind::Soldier => None,
        });
    let Some(unit) = state.army.get_mut(fighter.id) else {
        return;
    };
    if species.is_none() && !unit.sheet.is_active() {
        return;
    }
    let gain = grant_xp(
        unit,
        species.as_ref(),
        &state.catalog.variant_traits,
        amount,
        cap,
    );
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
