//! 시작 정보·재접속 스냅샷 변환.

use living_world_rules::battle as rules;

use super::super::frame::{BattleFrame, UnitState};
use super::super::message::BattleSnapshot;
use super::super::start::{
    BattleMap, BattleSetting, BattleStartInfo, BattleUnitInfo, UnitAppearance,
};
use super::frame::{cooldowns, frame_unit};
use crate::squad::UnitSkillState;

const MILLIS_PER_SECOND: u32 = 1000;

impl From<&rules::BattleState> for BattleStartInfo {
    /// 시작(또는 현재) 상태에서 정적 정보를 뽑는다.
    fn from(state: &rules::BattleState) -> BattleStartInfo {
        let config = &state.config;
        BattleStartInfo {
            battle_id: state.battle_id.into(),
            map: BattleMap {
                width: config.map_width,
                height: config.map_height,
            },
            tick_ms: MILLIS_PER_SECOND / config.ticks_per_second.max(1),
            max_ticks: config.max_ticks,
            setting: state.terrain.map(|terrain| BattleSetting { terrain }),
            place: None,
            units: state
                .units
                .iter()
                .map(|u| BattleUnitInfo {
                    id: u.id,
                    side: u.side.into(),
                    is_player: u.is_player_character,
                    owner: u.owner.filter(|_| state.is_joint()),
                    max_hp: u.stats.max_hp,
                    max_mp: u.stats.max_mp,
                    attack_range: u.attack_range,
                    appearance: u.look.as_ref().map(UnitAppearance::from),
                    level: u.level,
                    variant: u.variant.clone(),
                    skills: u
                        .unit_skills
                        .iter()
                        .map(|ability| UnitSkillState {
                            id: ability.id().to_owned(),
                            cooldown: None,
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}

impl From<&rules::BattleState> for BattleSnapshot {
    /// 재접속용: 정적 정보와 지금 틱의 프레임. 이번 틱 이벤트와 이동·공격 상태는 알 수 없어
    /// 비어 있고 살아 있는 유닛은 `idle` 이다.
    fn from(state: &rules::BattleState) -> BattleSnapshot {
        let units = state
            .units
            .iter()
            .map(|u| {
                frame_unit(
                    u.id,
                    u.position,
                    u.hp,
                    u.mp,
                    cooldowns(&u.cooldowns.active()),
                    if u.is_withdrawn() {
                        UnitState::Withdrawn
                    } else if u.fleeing {
                        UnitState::Fleeing
                    } else if u.is_alive() {
                        UnitState::Idle
                    } else {
                        UnitState::Defeated
                    },
                )
            })
            .collect();
        BattleSnapshot {
            start: state.into(),
            frame: BattleFrame {
                battle_id: state.battle_id.into(),
                tick: state.tick,
                units,
                events: Vec::new(),
                available_actions: Vec::new(),
            },
        }
    }
}

impl From<&rules::UnitLook> for UnitAppearance {
    fn from(look: &rules::UnitLook) -> UnitAppearance {
        UnitAppearance {
            species: look.species.clone(),
            job: look.job.map(Into::into),
            weapon_type: look.weapon_type.map(Into::into),
            mercenary: look.mercenary.then_some(true),
        }
    }
}
