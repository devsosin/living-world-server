//! 틱 결과 → 프레임·이벤트 변환.

use std::collections::{HashMap, HashSet};

use living_world_domain::EntityId;
use living_world_rules::battle as rules;

use super::super::frame::{BattleFrame, Cooldown, FrameEvent, FrameUnit, UnitState};

/// 좌표를 소수 둘째 자리로 반올림하는 배수.
const POSITION_SCALE: f64 = 100.0;

impl FrameEvent {
    /// `from_rules` 와 같지만 포획 몬스터의 고유 스킬 발동은 틱을 담은 `unit_skill_used` 로 바꾼다.
    pub fn from_rules_at(event: &rules::BattleEvent, tick: u32) -> FrameEvent {
        match *event {
            rules::BattleEvent::SkillUsed {
                unit,
                skill,
                target,
                damage,
            } if skill.is_unit_skill() => FrameEvent::UnitSkillUsed {
                unit,
                skill: skill.id().to_owned(),
                target,
                tick,
                damage,
            },
            _ => FrameEvent::from_rules(event),
        }
    }

    /// 프레임에 실을 이벤트.
    pub fn from_rules(event: &rules::BattleEvent) -> FrameEvent {
        match *event {
            rules::BattleEvent::Attacked {
                attacker,
                target,
                hit,
                damage,
                critical,
                target_hp,
            } => FrameEvent::Attacked {
                attacker,
                target,
                hit,
                damage,
                critical,
                target_hp,
            },
            rules::BattleEvent::Defeated { unit } => FrameEvent::Defeated { unit },
            rules::BattleEvent::Withdrew { unit } => FrameEvent::Withdrew { unit },
            rules::BattleEvent::SkillUsed {
                unit,
                skill,
                target,
                damage,
            } => FrameEvent::SkillUsed {
                unit,
                skill: skill.id().to_owned(),
                target,
                damage,
            },
            rules::BattleEvent::Healed {
                unit,
                target,
                amount,
                target_hp,
            } => FrameEvent::Healed {
                unit,
                target,
                amount,
                target_hp,
            },
            rules::BattleEvent::TameAttempted {
                unit,
                target,
                success,
            } => FrameEvent::TameAttempted {
                unit,
                target,
                success,
            },
        }
    }
}

impl BattleFrame {
    /// 틱 결과를 프레임으로 바꾼다. `previous` 는 직전 틱의 유닛 상태(첫 틱은 `None`)로,
    /// 위치가 달라졌으면 `moving` 으로 표시하는 데 쓴다.
    pub fn from_tick(
        battle_id: rules::BattleId,
        result: &rules::TickResult,
        previous: Option<&[rules::UnitFrame]>,
    ) -> BattleFrame {
        let acting = |wanted_cast: bool| -> HashSet<EntityId> {
            result
                .events
                .iter()
                .filter_map(|e| match e {
                    rules::BattleEvent::Attacked { attacker, .. } if !wanted_cast => {
                        Some(*attacker)
                    }
                    rules::BattleEvent::SkillUsed { unit, skill, .. }
                        if wanted_cast && !skill.is_unit_skill() =>
                    {
                        Some(*unit)
                    }
                    _ => None,
                })
                .collect()
        };
        let (attackers, casters) = (acting(false), acting(true));
        let before: HashMap<EntityId, rules::Vec2> = previous
            .map(|prev| prev.iter().map(|p| (p.id, p.position)).collect())
            .unwrap_or_default();
        let units = result
            .units
            .iter()
            .map(|u| {
                let moved = before.get(&u.id).is_some_and(|&p| p != u.position);
                let state = if u.withdrawn {
                    UnitState::Withdrawn
                } else if u.hp == 0 {
                    UnitState::Defeated
                } else if u.fleeing {
                    UnitState::Fleeing
                } else if casters.contains(&u.id) {
                    UnitState::Casting
                } else if attackers.contains(&u.id) {
                    UnitState::Attacking
                } else if moved {
                    UnitState::Moving
                } else {
                    UnitState::Idle
                };
                frame_unit(u.id, u.position, u.hp, u.mp, cooldowns(&u.cooldowns), state)
            })
            .collect();
        BattleFrame {
            battle_id: battle_id.into(),
            tick: result.tick,
            units,
            events: result
                .events
                .iter()
                .map(|event| FrameEvent::from_rules_at(event, result.tick))
                .collect(),
            available_actions: Vec::new(),
        }
    }
}

pub(super) fn cooldowns(active: &[rules::AbilityCooldown]) -> Vec<Cooldown> {
    active
        .iter()
        .map(|c| Cooldown {
            skill: c.ability.id().to_owned(),
            ticks: c.ticks,
        })
        .collect()
}

pub(super) fn frame_unit(
    id: EntityId,
    position: rules::Vec2,
    hp: u32,
    mp: u32,
    cd: Vec<Cooldown>,
    state: UnitState,
) -> FrameUnit {
    FrameUnit {
        id,
        pos: [round_position(position.x), round_position(position.y)],
        hp,
        mp,
        cd,
        state,
    }
}

fn round_position(value: f64) -> f64 {
    (value * POSITION_SCALE).round() / POSITION_SCALE
}
