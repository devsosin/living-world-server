//! 스킬 서비스 (design/21): 발견 평가·숙련·무기 숙련을 한 곳에 모은다. 서버가 확정한 사건만 읽고
//! (클라이언트·AI 는 발견을 일으킬 수 없다), 같은 입력이면 같은 결과다. 발견 조건은 어떤 이벤트·응답에도 싣지 않는다.

use living_world_domain::character::{Character, Skill, SkillKind as DomainKind, StatKind};
use living_world_domain::ids::SkillId;
use living_world_domain::item::WeaponType;
use living_world_protocol::{
    EventBody, MasteryFill, SkillDef, SkillKind, SkillProgress, StatKey, StateVersion,
    WeaponProficiency,
};
use living_world_rules::battle::{
    Ability, AbilityGrant, BattleOutcome, Combatant, Side, SkillLoadout,
};
use living_world_rules::skill::{
    SkillEvent, apply_event, check_requirements, mastery_fill, proficiency_progress,
    record_weapon_hits, train_skill,
};

use super::effective;
use super::skill_text;
use crate::battle::BattleReport;
use crate::world::types::WorldState;

/// 조련 스킬 ID (포획 식의 조련 항과 `character.taming` 이 이 숙련을 따른다).
const TAMING: &str = "taming";

/// 발견·숙련 변화를 모아 한 번의 상태 변경(`state_version` + 1)으로 이벤트를 남긴다.
#[derive(Default)]
struct Changes {
    events: Vec<(String, EventBody)>,
}

impl Changes {
    fn discover(&mut self, state: &mut WorldState, event: SkillEvent) {
        for skill in apply_event(&mut state.character, &event) {
            self.events.push((
                skill_text::discovered(&skill),
                EventBody::SkillDiscovered { skill },
            ));
        }
    }

    fn train(&mut self, state: &mut WorldState, skill: &str, times: u32) {
        if times == 0 {
            return;
        }
        let id = SkillId::new(skill);
        if let Some(level) = train_skill(&mut state.character, &id, times) {
            self.events.push((
                skill_text::mastery_up(&id, level),
                EventBody::SkillMasteryUp { skill: id, level },
            ));
        }
        if skill == TAMING {
            state.character.taming = taming_mastery(&state.character);
        }
    }

    fn weapon(&mut self, state: &mut WorldState, weapon: WeaponType, hits: u32) {
        if hits == 0 {
            return;
        }
        if let Some(level) = record_weapon_hits(&mut state.character, weapon, hits) {
            self.events.push((
                skill_text::weapon_up(weapon, level),
                EventBody::WeaponProficiencyUp {
                    weapon_type: weapon.into(),
                    level,
                },
            ));
        }
    }

    fn commit(self, state: &mut WorldState) {
        if self.events.is_empty() {
            return;
        }
        state.state_version = StateVersion(state.state_version.0 + 1);
        for (text, body) in self.events {
            state.append_event(text, body);
        }
    }
}

/// 포획 식의 조련 항: 조련 스킬의 숙련 단계 (발견 전이면 0).
pub(super) fn taming_mastery(character: &Character) -> u32 {
    character
        .mastery_of(&SkillId::new(TAMING))
        .unwrap_or_default()
}

/// 발견한 스킬의 숙련을 `times` 만큼 올린다 (미발견이면 아무 일도 없다).
pub(super) fn train(state: &mut WorldState, skill: &str, times: u32) {
    let mut changes = Changes::default();
    changes.train(state, skill, times);
    changes.commit(state);
}

/// 이 전투에서 플레이어가 쓸 스킬: 발견한 전투 스킬만, 숙련 단계와 스탯 요건 판정을 담는다 (D-035·D-039).
pub(super) fn loadout(state: &WorldState) -> SkillLoadout {
    let stats = effective::stats(state);
    let grants = [
        Ability::Guard,
        Ability::Fireball,
        Ability::PowerStrike,
        Ability::AimedShot,
    ]
    .into_iter()
    .filter_map(|ability| {
        let id = SkillId::new(ability.id());
        let mastery = state.character.mastery_of(&id)?;
        let unmet = state
            .catalog
            .skills
            .iter()
            .find(|def| def.id == id)
            .and_then(|def| check_requirements(def, &stats).err());
        Some(AbilityGrant {
            ability,
            mastery,
            unmet,
        })
    })
    .collect();
    SkillLoadout { grants }
}

/// 전투 결과를 스킬·무기 숙련에 반영한다 (`battle_ended` 뒤, 한 번의 상태 변경):
/// 포획 시도 → 쓴 스킬의 숙련 → 무기 숙련 → 전투 사건으로 새로 발견되는 스킬.
pub(super) fn after_battle(state: &mut WorldState, report: &BattleReport) {
    let Some(player) = report
        .state
        .units
        .iter()
        .find(|unit| unit.is_player_character)
    else {
        return;
    };
    let counters = player.counters;
    let mut changes = Changes::default();

    if counters.tame_attempts > 0 {
        changes.discover(state, SkillEvent::CaptureAttempted);
        changes.train(state, TAMING, counters.tame_attempts);
    }
    for ability in Ability::ALL
        .into_iter()
        .filter(|ability| *ability != Ability::Tame)
    {
        changes.train(state, ability.id(), counters.used(ability));
    }
    let weapon = equipped_weapon(state);
    let weapon_hits = weapon.map(|weapon| (weapon, counters.attack_hits));
    if let Some(weapon) = weapon {
        changes.weapon(
            state,
            weapon,
            counters.attack_hits.saturating_add(counters.skill_hits),
        );
    }
    let event = SkillEvent::BattleEnded {
        won: matches!(report.state.outcome, Some(BattleOutcome::Victory(_))),
        lowest_hp_percent: lowest_hp_percent(player),
        weapon_hits,
        hits_taken: counters.hits_taken,
        with_army: report
            .state
            .units
            .iter()
            .any(|unit| unit.side == Side::Allied && !unit.is_player_character),
    };
    changes.discover(state, event);
    changes.commit(state);
}

/// 서버가 확정한 사건 하나를 스킬에 반영한다 (휴식 끝·상점 거래·흔적 조사 같은 호출 지점이 쓴다).
pub(super) fn on_event(state: &mut WorldState, event: SkillEvent) {
    let mut changes = Changes::default();
    changes.discover(state, event);
    changes.commit(state);
}

fn equipped_weapon(state: &WorldState) -> Option<WeaponType> {
    let id = state.character.equipment.weapon.as_ref()?;
    state
        .catalog
        .items
        .iter()
        .find(|item| &item.id == id)
        .and_then(|item| item.weapon_type)
}

/// 전투 중 가장 낮았던 HP 비율(퍼센트, 버림).
fn lowest_hp_percent(player: &Combatant) -> u32 {
    if player.stats.max_hp == 0 {
        return 100;
    }
    u32::try_from(u64::from(player.lowest_hp) * 100 / u64::from(player.stats.max_hp)).unwrap_or(100)
}

/// 스냅샷 `character.skill_progress`: 발견한 스킬의 숙련 단계와 모호한 `fill` (카운터·임계는 보내지 않는다).
pub(super) fn progress_view(character: &Character) -> Vec<SkillProgress> {
    character
        .skill_progress
        .iter()
        .map(|progress| SkillProgress {
            skill: progress.skill.clone(),
            mastery: progress.mastery(),
            fill: mastery_fill(progress.counter).map(MasteryFill::from_ratio),
        })
        .collect()
}

/// 스냅샷 `character.weapon_proficiency`: 계열별 단계와 정확한 진행.
pub(super) fn proficiency_view(character: &Character) -> Vec<WeaponProficiency> {
    character
        .weapon_proficiency
        .iter()
        .map(|entry| WeaponProficiency {
            weapon_type: entry.weapon_type.into(),
            level: entry.level(),
            progress: proficiency_progress(entry.counter),
        })
        .collect()
}

/// 스냅샷 `catalog.skills`: **발견한 스킬만**. 요건은 발견 뒤 공개하고, 효과 문장은 도달한 단계까지만 쓴다.
pub(super) fn catalog_view(state: &WorldState) -> Vec<SkillDef> {
    state
        .character
        .skill_progress
        .iter()
        .filter_map(|progress| {
            let def = state
                .catalog
                .skills
                .iter()
                .find(|def| def.id == progress.skill)?;
            Some(skill_def(def, progress.mastery()))
        })
        .collect()
}

pub(super) fn skill_def(def: &Skill, mastery: u32) -> SkillDef {
    let reached = usize::try_from(mastery).unwrap_or(usize::MAX);
    SkillDef {
        id: def.id.clone(),
        name: def.name.clone(),
        kind: match def.kind {
            DomainKind::Active { .. } => SkillKind::Active,
            DomainKind::Passive => skill_text::passive_kind(&def.id),
        },
        description: skill_text::description(&def.id),
        requirements: def
            .requirements
            .iter()
            .map(|requirement| (stat_key(requirement.stat), requirement.min))
            .collect(),
        mastery_effects: def.mastery_effects.iter().take(reached).cloned().collect(),
        icon: def.icon.clone(),
    }
}

fn stat_key(stat: StatKind) -> StatKey {
    match stat {
        StatKind::MaxHp => StatKey::MaxHp,
        StatKind::MaxMp => StatKey::MaxMp,
        StatKind::Attack => StatKey::Attack,
        StatKind::Defense => StatKey::Defense,
        StatKind::Accuracy => StatKey::Accuracy,
        StatKind::Evasion => StatKey::Evasion,
    }
}
