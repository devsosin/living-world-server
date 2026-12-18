//! 스킬 서비스 (design/21): 발견 평가·숙련·무기 숙련을 한 곳에 모은다. 서버가 확정한 사건만 읽고
//! (클라이언트·AI 는 발견을 일으킬 수 없다), 같은 입력이면 같은 결과다. 발견 조건은 어떤 이벤트·응답에도 싣지 않는다.

use living_world_domain::character::{
    Character, Skill, SkillKind as DomainKind, StatKind, codex_table,
};
use living_world_domain::ids::SkillId;
use living_world_domain::item::WeaponType;
use living_world_protocol::{
    EventBody, MasteryFill, PassiveView, SkillDef, SkillKind, SkillProgress, SkillSeenSource,
    StatKey, StateVersion, WeaponProficiency,
};
use living_world_rules::battle::{
    Ability, AbilityGrant, BattleOutcome, Combatant, Side, SkillLoadout,
};
use living_world_rules::movement::resting_point;
use living_world_rules::passive::{passive_effects, passive_progress};
use living_world_rules::skill::{
    LearnContext, SkillEvent, apply_event, check_requirements, learn_met, mastery_fill,
    proficiency_progress, skill_family_attack, train_skill,
};

use super::activity::{self, Activity};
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
        if !counts(state) {
            return;
        }
        for skill in apply_event(&mut state.character, &event) {
            self.events.push((
                skill_text::discovered(&skill),
                EventBody::SkillDiscovered { skill },
            ));
        }
    }

    /// 적이 쓴 스킬을 도감에 한 번만 올린다 (D-068). 익힌 것도, 이미 본 것도 아니고 정의가 있는 스킬만이다.
    fn see_enemy_skills(&mut self, state: &WorldState, report: &BattleReport) {
        let mut seen: Vec<SkillId> = Vec::new();
        for unit in report
            .state
            .units
            .iter()
            .filter(|u| u.side == Side::Hostile)
        {
            for ability in Ability::ALL
                .into_iter()
                .filter(|ability| unit.counters.used(*ability) > 0)
            {
                let id = SkillId::new(ability.id());
                let defined = state.catalog.skills.iter().any(|def| def.id == id);
                if defined
                    && !state.codex.contains(codex_table::SKILLS, &id.0)
                    && !seen.contains(&id)
                {
                    seen.push(id);
                }
            }
        }
        seen.sort();
        for skill in seen {
            self.events.push((
                skill_text::seen(&skill),
                EventBody::SkillSeen {
                    skill,
                    source: SkillSeenSource::Enemy,
                },
            ));
        }
    }

    /// 본 적만 있는 스킬의 익힘 조건을 판정한다 (D-074·D-080). 조건 하나라도 채우면 숙련 1 로 익히고 `skill_learned` 를 남긴다.
    /// 이번 전투에서 처음 본 스킬(`skill_seen` 이 이 묶음에 있다)도 같은 전투에서 판정한다.
    fn learn_seen(&mut self, state: &mut WorldState, report: &BattleReport, player: &Combatant) {
        let seen_now: Vec<SkillId> = self
            .events
            .iter()
            .filter_map(|(_, body)| match body {
                EventBody::SkillSeen { skill, .. } => Some(skill.clone()),
                _ => None,
            })
            .collect();
        let candidates: Vec<Skill> = state
            .catalog
            .skills
            .iter()
            .filter(|def| def.learn.is_some() && state.character.mastery_of(&def.id).is_none())
            .filter(|def| {
                seen_now.contains(&def.id) || state.codex.contains(codex_table::SKILLS, &def.id.0)
            })
            .cloned()
            .collect();
        if candidates.is_empty() {
            return;
        }
        let region = resting_point(&state.map, &state.character.position)
            .and_then(|point| state.map.region_at(point))
            .map(|region| region.id.clone());
        let stats = effective::stats(state);
        let outcome = &report.state.outcome;
        for def in candidates {
            let users: Vec<&Combatant> = report
                .state
                .units
                .iter()
                .filter(|unit| unit.side == Side::Hostile)
                .filter(|unit| enemy_uses(unit, &def.id) > 0)
                .collect();
            let context = LearnContext {
                enemy_uses: users.iter().map(|unit| enemy_uses(unit, &def.id)).sum(),
                survived: player.hp > 0 && !matches!(outcome, Some(BattleOutcome::Defeat(_))),
                won: matches!(outcome, Some(BattleOutcome::Victory(_))),
                user_defeated: users.iter().any(|unit| unit.hp == 0),
                lowest_hp_percent: lowest_hp_percent(player),
                region: region.as_ref(),
                stats,
            };
            if learn_met(&mut state.character, &def, &context)
                && state.character.discover_skill(def.id.clone())
            {
                self.events.push((
                    skill_text::learned(&def.id),
                    EventBody::SkillLearned { skill: def.id },
                ));
            }
        }
    }

    fn train(&mut self, state: &mut WorldState, skill: &str, times: u32) {
        if times == 0 || !counts(state) {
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

    /// 활동 이벤트(무기 적중·피격)를 단련 카운터에 반영한다 (활동 처리 한 곳: `activity`).
    fn activity(&mut self, state: &mut WorldState, activity: Activity) {
        self.events.extend(activity::apply(state, activity));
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

/// 스킬 숙련·발견이 쌓이는 때인가: 수련과 같은 규칙으로, 따라잡기 중이 아니고 접속 중일 때만이다 (#433).
fn counts(state: &WorldState) -> bool {
    !state.catching_up && state.signal.connected()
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

/// 그 유닛이 이번 전투에서 `skill` 을 쓴 횟수 (카탈로그 스킬이 아니면 0).
fn enemy_uses(unit: &Combatant, skill: &SkillId) -> u32 {
    Ability::ALL
        .into_iter()
        .find(|ability| ability.id() == skill.0)
        .map_or(0, |ability| unit.counters.used(ability))
}

/// 전투 중 가장 낮았던 HP 비율(퍼센트, 버림).
fn lowest_hp_percent(player: &Combatant) -> u32 {
    if player.stats.max_hp == 0 {
        return 100;
    }
    u32::try_from(u64::from(player.lowest_hp) * 100 / u64::from(player.stats.max_hp)).unwrap_or(100)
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
        let attack = family_attack(state, &id);
        let requires_weapon = missing_weapon(state, &id);
        Some(AbilityGrant {
            ability,
            mastery,
            unmet,
            attack,
            range_quarters: bow_range_quarters(state, ability),
            requires_weapon,
        })
    })
    .collect();
    SkillLoadout { grants }
}

/// 무기 기술인데 그 계열 무기를 들고 있지 않으면 필요한 계열 (28 부터, 그 스킬은 쓸 수 없다).
fn missing_weapon(state: &WorldState, id: &SkillId) -> Option<WeaponType> {
    let required = state
        .catalog
        .skills
        .iter()
        .find(|def| &def.id == id)?
        .required_weapon()?;
    (equipped_weapon(state) != Some(required)).then_some(required)
}

/// 스킬이 계열(`scales_as`)을 지정하고 그 계열 공격값이 유닛의 공격력과 다를 때만 값을 싣는다 (28 부터, design/33).
fn family_attack(state: &WorldState, id: &SkillId) -> Option<u32> {
    let family = state
        .catalog
        .skills
        .iter()
        .find(|def| &def.id == id)?
        .scales_as?;
    let attack = skill_family_attack(&state.character, &state.catalog.items, family);
    (attack != effective::stats(state).attack).then_some(attack)
}

/// 활 숙련(단련)의 조준 사격 사거리 보정 (1/4 칸, 활을 쥐었을 때만, 28 부터 읽는다).
fn bow_range_quarters(state: &WorldState, ability: Ability) -> u32 {
    if ability != Ability::AimedShot {
        return 0;
    }
    let weapon = state.character.weapon_type(&state.catalog.items);
    passive_effects(&state.character, weapon).bow_range_quarters
}

/// 전투 결과를 스킬·무기 숙련에 반영한다 (`battle_ended` 뒤, 한 번의 상태 변경):
/// 포획 시도 → 쓴 스킬의 숙련 → 무기 숙련 → 전투 사건으로 새로 발견되는 스킬.
pub(super) fn after_battle(state: &mut WorldState, report: &BattleReport) {
    let mut changes = Changes::default();
    changes.see_enemy_skills(state, report);
    let Some(player) = report
        .state
        .units
        .iter()
        .find(|unit| unit.is_player_character)
    else {
        changes.commit(state);
        return;
    };
    let counters = player.counters;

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
        changes.activity(
            state,
            Activity::WeaponHits {
                weapon,
                hits: counters.attack_hits.saturating_add(counters.skill_hits),
            },
        );
    }
    changes.activity(
        state,
        Activity::HitsTaken {
            hits: counters.hits_taken,
        },
    );
    changes.activity(
        state,
        Activity::BasicHits {
            weapon,
            hits: counters.attack_hits,
        },
    );
    changes.activity(
        state,
        Activity::Evades {
            count: counters.evades,
        },
    );
    let mp_uses = Ability::ALL
        .into_iter()
        .filter(|ability| *ability != Ability::Tame)
        .filter(|ability| ability.spec_at(&report.state.config, 1).mp_cost > 0)
        .map(|ability| counters.used(ability))
        .sum();
    changes.activity(state, Activity::MpSkills { count: mp_uses });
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
    changes.learn_seen(state, report, player);
    changes.commit(state);
}

/// 서버가 확정한 사건 하나를 스킬에 반영한다 (휴식 끝·상점 거래·흔적 조사 같은 호출 지점이 쓴다).
pub(super) fn on_event(state: &mut WorldState, event: SkillEvent) {
    let mut changes = Changes::default();
    changes.discover(state, event);
    changes.commit(state);
}

pub(super) fn equipped_weapon(state: &WorldState) -> Option<WeaponType> {
    let id = state.character.equipment.weapon.as_ref()?;
    state
        .catalog
        .items
        .iter()
        .find(|item| &item.id == id)
        .and_then(|item| item.weapon_type)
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

/// 스냅샷 `catalog.skills`: **발견한 스킬만** (D-035). 익힌 스킬(`learned`)은 요건과 도달한 단계까지의 효과를 싣고,
/// 본 적만 있는 스킬(D-068)은 이름·아이콘·설명만 싣는다. 익힌 것이 먼저(익힌 순), 본 것은 ID 순이다.
pub(super) fn catalog_view(state: &WorldState) -> Vec<SkillDef> {
    let equipped = equipped_weapon(state);
    let learned = state
        .character
        .skill_progress
        .iter()
        .filter_map(|progress| {
            let def = state
                .catalog
                .skills
                .iter()
                .find(|def| def.id == progress.skill)?;
            Some(skill_def(def, progress.mastery(), equipped))
        });
    let seen = state
        .catalog
        .skills
        .iter()
        .filter(|def| state.character.mastery_of(&def.id).is_none())
        .filter(|def| state.codex.contains(codex_table::SKILLS, &def.id.0))
        .map(seen_skill_def);
    let mut seen: Vec<SkillDef> = seen.collect();
    seen.sort_by(|a, b| a.id.cmp(&b.id));
    learned.chain(seen).collect()
}

/// 익힌 스킬의 정의 (요건·도달한 단계까지의 효과 포함).
pub(super) fn skill_def(def: &Skill, mastery: u32, equipped: Option<WeaponType>) -> SkillDef {
    let reached = usize::try_from(mastery).unwrap_or(usize::MAX);
    SkillDef {
        requirements: def
            .requirements
            .iter()
            .map(|requirement| (stat_key(requirement.stat), requirement.min))
            .collect(),
        mastery_effects: def.mastery_effects.iter().take(reached).cloned().collect(),
        learned: true,
        hint: None,
        usable: def
            .required_weapon()
            .is_none_or(|weapon| equipped == Some(weapon)),
        requires_weapon: def.required_weapon().map(Into::into),
        ..seen_skill_def(def)
    }
}

/// 본 적만 있는 스킬의 정의: 이름·분류·설명·아이콘뿐이고 쓸 수 없다 (`learned: false`).
pub(super) fn seen_skill_def(def: &Skill) -> SkillDef {
    SkillDef {
        id: def.id.clone(),
        name: def.name.clone(),
        kind: match def.kind {
            DomainKind::Active { .. } => SkillKind::Active,
            DomainKind::Passive => skill_text::passive_kind(&def.id),
        },
        description: skill_text::description(&def.id),
        requirements: Default::default(),
        mastery_effects: Vec::new(),
        icon: def.icon.clone(),
        hint: def.learn.as_ref().map(|learn| learn.hint.clone()),
        learned: false,
        usable: false,
        requires_weapon: None,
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

/// 스냅샷 `character.passives`: 걷기·맷집·무기 숙련의 단계와 거친 문구 (design/33, 숫자는 싣지 않는다).
pub(super) fn passives_view(character: &Character) -> Vec<PassiveView> {
    passive_progress(character)
        .into_iter()
        .map(|row| PassiveView {
            id: row.id.to_owned(),
            level: row.level,
            phrase: row.phrase().to_owned(),
        })
        .collect()
}
