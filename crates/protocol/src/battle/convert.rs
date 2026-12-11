//! `rules::battle` 타입 → wire 타입 변환. 단방향이며 I/O 가 없다.

use living_world_rules::battle as rules;

use super::end::{BattleEndInfo, BattleResult};
use super::frame::{BattleFrame, Cooldown, FrameEvent, FrameUnit, UnitState};
use super::id::{BattleId, BattleSide};
use super::message::BattleSnapshot;
use super::start::{BattleMap, BattleStartInfo, BattleUnitInfo};

/// 좌표를 소수 둘째 자리로 반올림하는 배수.
const POSITION_SCALE: f64 = 100.0;
const MILLIS_PER_SECOND: u32 = 1000;

impl From<rules::BattleId> for BattleId {
    fn from(id: rules::BattleId) -> BattleId {
        BattleId(id.0)
    }
}

impl From<rules::Side> for BattleSide {
    fn from(side: rules::Side) -> BattleSide {
        match side {
            rules::Side::Allied => BattleSide::Allied,
            rules::Side::Hostile => BattleSide::Hostile,
        }
    }
}

impl FrameEvent {
    /// 프레임에 실을 이벤트. 테이밍 시도(`TameRequested`)는 판정(server#8) 결과가 나올 때까지 싣지 않는다.
    pub fn from_rules(event: &rules::BattleEvent) -> Option<FrameEvent> {
        match *event {
            rules::BattleEvent::Attacked {
                attacker,
                target,
                hit,
                damage,
                target_hp,
            } => Some(FrameEvent::Attacked {
                attacker,
                target,
                hit,
                damage,
                target_hp,
            }),
            rules::BattleEvent::Defeated { unit } => Some(FrameEvent::Defeated { unit }),
            rules::BattleEvent::SkillUsed {
                unit,
                skill,
                target,
                ..
            } => Some(FrameEvent::SkillUsed {
                unit,
                skill: skill.id().to_owned(),
                target,
            }),
            rules::BattleEvent::TameRequested { .. } => None,
        }
    }
}

impl From<&rules::BattleOutcome> for BattleResult {
    fn from(outcome: &rules::BattleOutcome) -> BattleResult {
        match outcome {
            rules::BattleOutcome::Victory(reward) => BattleResult::Victory {
                experience: reward.experience,
                gold: reward.gold,
                drops: reward.drops.clone(),
            },
            rules::BattleOutcome::Defeat(penalty) => BattleResult::Defeat {
                hp_recovery_ratio: penalty.hp_recovery_ratio,
                experience_loss_ratio: penalty.experience_loss_ratio,
                injured_units: penalty.injured_units.clone(),
            },
            rules::BattleOutcome::Fled => BattleResult::Fled,
            rules::BattleOutcome::Draw => BattleResult::Draw,
        }
    }
}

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
            units: state
                .units
                .iter()
                .map(|u| BattleUnitInfo {
                    id: u.id,
                    side: u.side.into(),
                    is_player: u.is_player_character,
                    max_hp: u.stats.max_hp,
                    max_mp: u.stats.max_mp,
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
                    if u.is_alive() {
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
            },
        }
    }
}

fn cooldowns(active: &[rules::AbilityCooldown]) -> Vec<Cooldown> {
    active
        .iter()
        .map(|c| Cooldown {
            skill: c.ability.id().to_owned(),
            ticks: c.ticks,
        })
        .collect()
}

fn frame_unit(
    id: living_world_domain::EntityId,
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

impl BattleFrame {
    /// 틱 결과를 프레임으로 바꾼다. `previous` 는 직전 틱의 유닛 상태(첫 틱은 `None`)로,
    /// 위치가 달라졌으면 `moving` 으로 표시하는 데 쓴다.
    pub fn from_tick(
        battle_id: rules::BattleId,
        result: &rules::TickResult,
        previous: Option<&[rules::UnitFrame]>,
    ) -> BattleFrame {
        let acting = |wanted_cast: bool| -> Vec<_> {
            result
                .events
                .iter()
                .filter_map(|e| match e {
                    rules::BattleEvent::Attacked { attacker, .. } if !wanted_cast => {
                        Some(*attacker)
                    }
                    rules::BattleEvent::SkillUsed { unit, .. } if wanted_cast => Some(*unit),
                    _ => None,
                })
                .collect()
        };
        let (attackers, casters) = (acting(false), acting(true));
        let units = result
            .units
            .iter()
            .map(|u| {
                let moved = previous
                    .and_then(|prev| prev.iter().find(|p| p.id == u.id))
                    .is_some_and(|p| p.position != u.position);
                let state = if u.hp == 0 {
                    UnitState::Defeated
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
                .filter_map(FrameEvent::from_rules)
                .collect(),
        }
    }
}

impl BattleEndInfo {
    /// 종료 틱 결과에서 만든다. 끝나지 않은 틱이면 `None`.
    pub fn from_tick(
        battle_id: rules::BattleId,
        result: &rules::TickResult,
    ) -> Option<BattleEndInfo> {
        result.outcome.as_ref().map(|outcome| BattleEndInfo {
            battle_id: battle_id.into(),
            tick: result.tick,
            result: outcome.into(),
        })
    }
}
