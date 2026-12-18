//! 정적 월드 검증: 지도 그래프, ID 중복, 참조, 시작 캐릭터.

use std::collections::HashSet;

use super::errors::WorldError;
use super::scene::is_asset_name;
use super::types::StaticWorld;
use crate::character::{
    ClassKind, ClassRequirement, Job, LearnCondition, MAX_LEVEL, PASSIVES, PROGRESS_SCALE,
    TrainingSource, class_def, level_for_exp,
};
use crate::ids::{ItemId, MonsterSpeciesId, SkillId};
use crate::item::{Item, ItemKind, ItemRarity};
use crate::map::LocationKind;
use crate::monster::TraitEffect;
use crate::npc::ChoiceAction;
use crate::time::Position;
use crate::unit::{JOB_TIER_MAX, JOB_TIMIDITY_MAX, UnitJobDef, UnitKind, unit_job};

/// 특성 효과가 가리킬 수 있는 고유 스킬 ID.
const TRAIT_SKILLS: [&str; 2] = ["pack_hunt", "charge"];

impl StaticWorld {
    /// 데이터 일관성을 검사한다: 지도 그래프, ID 중복, 참조, 시작 캐릭터.
    ///
    /// # Errors
    /// 처음 발견한 문제를 돌려준다.
    pub fn validate(&self) -> Result<(), WorldError> {
        self.map.validate(&self.start_location)?;
        self.validate_catalogs()?;
        self.validate_classes()?;
        self.validate_references()?;
        self.validate_shops()?;
        self.validate_unit_jobs()?;
        self.validate_training()?;
        self.validate_training_stages()?;
        self.validate_scenes()?;
        self.validate_taverns()?;
        self.validate_politics()?;
        self.validate_npcs()?;
        self.validate_roamers()?;
        self.validate_trails()?;
        self.validate_dungeons()?;
        self.validate_character()
    }

    fn validate_catalogs(&self) -> Result<(), WorldError> {
        ensure_unique("몬스터 종", self.species.iter().map(|s| &s.id.0))?;
        ensure_unique("조우 테이블", self.encounter_tables.iter().map(|t| &t.id.0))?;
        ensure_unique("스킬", self.skills.iter().map(|s| &s.id.0))?;
        self.validate_learn_conditions()?;
        ensure_unique("아이템", self.items.iter().map(|i| &i.id.0))?;
        self.items.iter().try_for_each(Item::validate)?;
        ensure_unique("드롭 테이블", self.drop_tables.iter().map(|t| &t.species.0))?;
        self.validate_variants()?;
        Ok(())
    }

    /// 개체 변이 정의: ID 중복, 없는 종·특성 참조, 고유 스킬 효과의 스킬 ID.
    fn validate_variants(&self) -> Result<(), WorldError> {
        ensure_unique("개체 특성", self.variant_traits.iter().map(|t| &t.id))?;
        ensure_unique("개체 칭호", self.variant_titles.iter().map(|t| &t.id))?;
        for def in &self.variant_traits {
            self.require_species(&def.species)?;
            for effect in &def.effects {
                if let TraitEffect::SkillPower { skill, .. }
                | TraitEffect::SkillCooldownCut { skill, .. } = effect
                    && !TRAIT_SKILLS.contains(&skill.as_str())
                {
                    return Err(unknown("고유 스킬", skill));
                }
            }
        }
        for title in &self.variant_titles {
            if !self.variant_traits.iter().any(|t| t.id == title.id) {
                return Err(unknown("개체 특성", &title.id));
            }
        }
        Ok(())
    }

    /// 직업 정의: ID 중복·종류와 직업 불일치·성장 표 누락·없는 스킬 참조·0 단계 숙련 요건을 막는다.
    /// 정의가 있으면 모든 직업이 빠짐없이 있어야 한다 (시작 실패로 시드 누락을 알린다).
    fn validate_classes(&self) -> Result<(), WorldError> {
        let ids: Vec<String> = self
            .classes
            .iter()
            .map(|def| format!("{:?}", def.id))
            .collect();
        ensure_unique("직업", ids.iter())?;
        for def in &self.classes {
            let kind_fits = match def.kind {
                ClassKind::Starting => def.id == Job::Adventurer,
                ClassKind::Basic => def.id.is_basic(),
                ClassKind::Advanced => def.id.is_advanced(),
            };
            if !kind_fits {
                return Err(WorldError::InvalidClass(format!("{:?}", def.id)));
            }
            let present = [
                def.base.is_some(),
                def.growth.is_some(),
                def.recommended_stat.is_some(),
            ];
            // 성장 표(base·growth·recommended_stat)는 기본 직업·모험가에 전부, 전직 직업에는 하나도 없다.
            let expected = def.kind != ClassKind::Advanced;
            if present.iter().any(|&has| has != expected) {
                return Err(WorldError::InvalidClass(format!(
                    "{:?}: 성장 표 필드가 종류와 맞지 않는다",
                    def.id
                )));
            }
            if let Some(skill) = &def.grants_skill {
                self.require_skill(skill)?;
            }
            for requirement in &def.requirements {
                match requirement {
                    ClassRequirement::WeaponProficiency { level, .. } if *level == 0 => {
                        return Err(WorldError::InvalidClass(format!("{:?}: 단계 0", def.id)));
                    }
                    ClassRequirement::WeaponProficiency { .. } => {}
                    ClassRequirement::SkillDiscovered { skill } => self.require_skill(skill)?,
                    ClassRequirement::StatBaseAtLeast { .. } => {}
                    ClassRequirement::PassiveAtLeast { passive, level } => {
                        require_passive(passive, *level)?;
                    }
                    ClassRequirement::EventCompleted { event } => {
                        if !self.npc_event_exists(event) {
                            return Err(WorldError::InvalidClass(format!(
                                "{:?}: 이벤트 {event} 를 끝내는 NPC 선택지가 없다",
                                def.id
                            )));
                        }
                    }
                }
            }
        }
        let missing = [
            Job::Adventurer,
            Job::Warrior,
            Job::Mage,
            Job::Scout,
            Job::Ranger,
            Job::Merchant,
        ]
        .into_iter()
        .find(|job| !self.classes.is_empty() && class_def(&self.classes, *job).is_none());
        match missing {
            Some(job) => Err(WorldError::InvalidClass(format!("{job:?}: 정의 없음"))),
            None => Ok(()),
        }
    }

    fn validate_references(&self) -> Result<(), WorldError> {
        for location in &self.map.locations {
            let Some(table) = &location.encounter_table else {
                continue;
            };
            if !self.encounter_tables.iter().any(|t| &t.id == table) {
                return Err(unknown("조우 테이블", &table.0));
            }
        }
        for entry in self.encounter_tables.iter().flat_map(|t| &t.entries) {
            self.require_species(&entry.species)?;
        }
        for unit in self.army.units() {
            if let UnitKind::CapturedMonster { species } = &unit.kind {
                self.require_species(species)?;
            }
        }
        for skill in &self.character.skills {
            self.require_skill(skill)?;
        }
        for stack in &self.character.inventory.stacks {
            self.require_item(&stack.item)?;
        }
        for id in self.character.equipment.worn() {
            self.require_item(id)?;
        }
        for table in &self.drop_tables {
            self.require_species(&table.species)?;
            if table.rolls == 0 || table.entries.is_empty() {
                return Err(WorldError::InvalidDrops(table.species.0.clone()));
            }
            for entry in &table.entries {
                self.require_item(&entry.item)?;
                if entry.weight == 0 || entry.min == 0 || entry.min > entry.max {
                    return Err(WorldError::InvalidDrops(table.species.0.clone()));
                }
            }
        }
        Ok(())
    }

    /// 상점: 정착지마다 하나, 재고는 카탈로그 아이템, 희귀 장비는 팔지 않고 가격은 기준가 이상
    /// (사고팔아 금화가 느는 순환이 없도록).
    fn validate_shops(&self) -> Result<(), WorldError> {
        ensure_unique("상점", self.shops.iter().map(|s| &s.id))?;
        ensure_unique("상점 위치", self.shops.iter().map(|s| &s.location.0))?;
        for shop in &self.shops {
            let location = self
                .map
                .location(&shop.location)
                .ok_or_else(|| unknown("장소", &shop.location.0))?;
            if location.kind != LocationKind::Settlement {
                return Err(WorldError::InvalidShop(format!(
                    "{}: 정착지가 아니다",
                    shop.id
                )));
            }
            for entry in &shop.stock {
                self.require_item(&entry.item)?;
                let def = self.items.iter().find(|i| i.id == entry.item);
                let invalid = def.is_none_or(|def| {
                    entry.price == 0
                        || entry.price < def.value
                        || def.rarity == Some(ItemRarity::Rare)
                        || def.kind == ItemKind::Material
                });
                if invalid {
                    return Err(WorldError::InvalidShop(format!(
                        "{}: {}",
                        shop.id, entry.item.0
                    )));
                }
            }
        }
        Ok(())
    }
    /// 수련 활동표: 출처마다 행 하나, 임계는 1~막대 크기(단위가 0이 되지 않게), 장소 제한은 지도에 있는 장소다.
    fn validate_training(&self) -> Result<(), WorldError> {
        let bad = |id: &str, reason: &str| WorldError::InvalidTraining(format!("{id}: {reason}"));
        for source in TrainingSource::ALL {
            if self.training.iter().filter(|def| def.id == source).count() != 1 {
                return Err(bad(&format!("{source:?}"), "출처마다 행이 하나여야 한다"));
            }
        }
        for def in &self.training {
            let id = format!("{:?}", def.id);
            if !(1..=PROGRESS_SCALE).contains(&def.threshold) || def.battle_cap == Some(0) {
                return Err(bad(
                    &id,
                    "임계는 1~막대 크기, 전투 상한은 1 이상이어야 한다",
                ));
            }
            if let Some(place) = def.locations.iter().find(|place| {
                !self
                    .map
                    .locations
                    .iter()
                    .any(|location| location.id.0 == **place)
            }) {
                return Err(bad(&id, &format!("지도에 없는 장소 {place}")));
            }
        }
        Ok(())
    }

    /// 수련 단계: ID 중복 없음, 장소는 지도의 정착지, 레벨 구간은 1~최고 레벨 안의 비지 않은 구간이다.
    fn validate_training_stages(&self) -> Result<(), WorldError> {
        let bad = |id: &str, reason: &str| WorldError::InvalidTraining(format!("{id}: {reason}"));
        ensure_unique(
            "수련 단계",
            self.training_stages.iter().map(|stage| &stage.id),
        )?;
        for stage in &self.training_stages {
            if stage.locations.is_empty()
                || stage.level_min == 0
                || stage.level_min > stage.level_max
                || stage.level_max > MAX_LEVEL
                || stage.point_cap == 0
                || stage.daily_cap == 0
                || stage.hits_per_point == 0
            {
                return Err(bad(
                    &stage.id,
                    "장소가 있고, 레벨 구간은 1~최고 레벨 안의 비지 않은 구간이고, 상한·일 상한·점수당 타수는 1 이상이어야 한다",
                ));
            }
            let unknown = stage.locations.iter().find(|place| {
                !self.map.locations.iter().any(|location| {
                    location.id.0 == **place && location.kind == LocationKind::Settlement
                })
            });
            if !self.npcs.iter().any(|npc| npc.id.0 == stage.affinity.npc)
                || stage.affinity.hits_per_point == 0
                || stage.affinity.hit_day_cap == 0
                || stage.affinity.job_day_cap < stage.affinity.job_gain
            {
                return Err(bad(
                    &stage.id,
                    "호감도 NPC 가 없거나 호감도 규칙의 수치가 맞지 않는다",
                ));
            }
            if let Some(place) = unknown {
                return Err(bad(
                    &stage.id,
                    &format!("지도에 없거나 정착지가 아닌 장소 {place}"),
                ));
            }
        }
        Ok(())
    }

    /// 장면 표: ID 중복 없음, 후보가 하나 이상이고 모두 자산 이름 규칙에 맞으며 중복이 없다, 지역 조건은 지도의 지역이다.
    fn validate_scenes(&self) -> Result<(), WorldError> {
        let bad = |id: &str, reason: &str| WorldError::InvalidScene(format!("{id}: {reason}"));
        ensure_unique("장면 표", self.scenes.iter().map(|rule| &rule.id))?;
        for rule in &self.scenes {
            if rule.art.is_empty() || !rule.art.iter().all(|name| is_asset_name(name)) {
                return Err(bad(
                    &rule.id,
                    "후보 자산 이름이 하나 이상이고 소문자·숫자·밑줄만이어야 한다",
                ));
            }
            if ensure_unique("장면 후보", rule.art.iter()).is_err() {
                return Err(bad(&rule.id, "후보 자산 이름이 겹친다"));
            }
            let unknown = rule
                .region
                .as_ref()
                .filter(|region| !self.map.regions.iter().any(|known| known.id.0 == **region));
            if let Some(region) = unknown {
                return Err(bad(&rule.id, &format!("지도에 없는 지역 {region}")));
            }
        }
        Ok(())
    }

    /// 용병 직업 표: ID 중복 없음, 라인·단계마다 행 하나, 단계 1~3, 1·2단계는 같은 라인의 다음 단계로 승급하고(요구 레벨
    /// 1~최고 레벨, 비용 양수) 3단계는 끝이다 (승급 조건 0).
    fn validate_unit_jobs(&self) -> Result<(), WorldError> {
        ensure_unique("유닛 직업", self.unit_jobs.iter().map(|job| &job.id))?;
        for job in &self.unit_jobs {
            let same_slot = self
                .unit_jobs
                .iter()
                .filter(|other| other.line == job.line && other.tier == job.tier)
                .count();
            if !(1..=JOB_TIER_MAX).contains(&job.tier) || same_slot != 1 {
                return Err(bad_job(
                    job,
                    "단계는 1~3 이고 라인마다 단계당 하나여야 한다",
                ));
            }
            if job.base.is_zero() || job.growth.is_zero() {
                return Err(bad_job(job, "기본 스탯·성장이 비었다"));
            }
            if job.timidity > JOB_TIMIDITY_MAX {
                return Err(bad_job(job, "겁은 0~100 이어야 한다"));
            }
            match &job.promote_to {
                Some(next) => {
                    let Some(target) = unit_job(&self.unit_jobs, next) else {
                        return Err(bad_job(job, "승급 대상 행이 없다"));
                    };
                    let level_ok = (1..=MAX_LEVEL).contains(&job.min_level);
                    if target.line != job.line || target.tier != job.tier + 1 {
                        return Err(bad_job(job, "승급 대상은 같은 라인의 다음 단계여야 한다"));
                    }
                    if !level_ok {
                        return Err(bad_job(job, "승급 요구 레벨(1~최고)이 필요하다"));
                    }
                    if job.min_wins == 0
                        || job.min_service_days == 0
                        || job.line_count == 0
                        || job.cost != 0
                    {
                        return Err(bad_job(
                            job,
                            "승급 조건(승전·근속·주특기 횟수 > 0)이 필요하고 골드는 없다",
                        ));
                    }
                    if job.needs_boss != (target.tier == JOB_TIER_MAX) {
                        return Err(bad_job(job, "보스 동행은 최종 단계로 가는 행만 요구한다"));
                    }
                }
                None => {
                    if job.tier != JOB_TIER_MAX
                        || job.min_level != 0
                        || job.min_wins != 0
                        || job.min_service_days != 0
                        || job.line_count != 0
                        || job.needs_boss
                        || job.cost != 0
                    {
                        return Err(bad_job(job, "끝 단계(3)만 승급 대상이 없고 조건은 0 이다"));
                    }
                }
            }
        }
        Ok(())
    }

    /// 주점: 정착지마다 하나, 후보는 ID 가 겹치지 않고 계약금·일급·최대 HP 가 양수, 요구 레벨은 1~최고 레벨, 직업은 1단계 행.
    fn validate_taverns(&self) -> Result<(), WorldError> {
        ensure_unique("주점", self.taverns.iter().map(|t| &t.id))?;
        ensure_unique("주점 위치", self.taverns.iter().map(|t| &t.location.0))?;
        for tavern in &self.taverns {
            let location = self
                .map
                .location(&tavern.location)
                .ok_or_else(|| unknown("장소", &tavern.location.0))?;
            if location.kind != LocationKind::Settlement {
                return Err(WorldError::InvalidTavern(format!(
                    "{}: 정착지가 아니다",
                    tavern.id
                )));
            }
            ensure_unique("용병 후보", tavern.candidates.iter().map(|c| &c.id))?;
            for preset in &tavern.candidates {
                let invalid = preset.wage == 0
                    || preset.signing_fee == 0
                    || preset.stats.max_hp == 0
                    || !(1..=MAX_LEVEL).contains(&preset.required_level)
                    || preset.job.as_deref().is_some_and(|id| {
                        unit_job(&self.unit_jobs, id).is_none_or(|job| job.tier != 1)
                    });
                if invalid {
                    return Err(WorldError::InvalidTavern(format!(
                        "{}: {}",
                        tavern.id, preset.id
                    )));
                }
            }
        }
        Ok(())
    }

    /// 어떤 NPC 선택지가 그 이벤트를 완료시키는가.
    fn npc_event_exists(&self, event: &str) -> bool {
        self.npcs
            .iter()
            .flat_map(|npc| &npc.dialogue)
            .flat_map(|node| &node.choices)
            .any(|choice| {
                matches!(&choice.action, Some(ChoiceAction::CompleteEvent { event: id }) if id == event)
            })
    }

    /// NPC: ID 유일, 장소·세력·직업 참조가 있고 대화 트리가 닫혀 있다. 직업 행동은 종류가 맞아야 한다.
    fn validate_npcs(&self) -> Result<(), WorldError> {
        ensure_unique("NPC", self.npcs.iter().map(|npc| &npc.id.0))?;
        for npc in &self.npcs {
            self.map
                .location(&npc.location)
                .ok_or_else(|| unknown("장소", &npc.location.0))?;
            if let Some(faction) = &npc.faction
                && !self.factions.iter().any(|f| &f.id == faction)
            {
                return Err(unknown("세력", &faction.0));
            }
            npc.validate_dialogue().map_err(WorldError::InvalidNpc)?;
            for choice in npc.dialogue.iter().flat_map(|node| &node.choices) {
                let Some(action) = &choice.action else {
                    continue;
                };
                let (class, kind) = match action {
                    ChoiceAction::ChooseClass { class } => (*class, ClassKind::Basic),
                    ChoiceAction::AdvanceClass { class } => (*class, ClassKind::Advanced),
                    ChoiceAction::CompleteEvent { event } if event.trim().is_empty() => {
                        return Err(WorldError::InvalidNpc(format!(
                            "{}: 선택지 {} 의 이벤트 ID 가 비어 있다",
                            npc.id.0, choice.id
                        )));
                    }
                    ChoiceAction::CompleteEvent { .. } => continue,
                };
                if self
                    .classes
                    .iter()
                    .find(|def| def.id == class)
                    .map(|def| def.kind)
                    != Some(kind)
                {
                    return Err(WorldError::InvalidNpc(format!(
                        "{}: 선택지 {} 의 직업 행동이 직업 정의와 맞지 않는다",
                        npc.id.0, choice.id
                    )));
                }
            }
        }
        Ok(())
    }

    fn validate_character(&self) -> Result<(), WorldError> {
        let character = &self.character;
        match &character.position {
            Position::AtNode { location } if self.map.location(location).is_some() => {}
            Position::AtNode { location } => return Err(unknown("장소", &location.0)),
            Position::AtPoint { .. }
            | Position::OnPath { .. }
            | Position::OnRoute { .. }
            | Position::StoppedOnRoute { .. } => {
                return Err(WorldError::InvalidCharacter("시작은 노드 위여야 한다"));
            }
        }
        if level_for_exp(character.exp) != character.level {
            return Err(WorldError::InvalidCharacter("레벨이 경험치와 맞지 않는다"));
        }
        if character.hp > character.stats.max_hp || character.mp > character.stats.max_mp {
            return Err(WorldError::InvalidCharacter("HP/MP 가 최대치를 넘는다"));
        }
        Ok(())
    }

    pub(super) fn require_species(&self, id: &MonsterSpeciesId) -> Result<(), WorldError> {
        if self.species.iter().any(|s| &s.id == id) {
            Ok(())
        } else {
            Err(unknown("몬스터 종", &id.0))
        }
    }

    /// 익힘 조건(D-080)이 가리키는 스킬·지역이 있는지 본다.
    fn validate_learn_conditions(&self) -> Result<(), WorldError> {
        for learn in self.skills.iter().filter_map(|skill| skill.learn.as_ref()) {
            for condition in &learn.conditions {
                match condition {
                    LearnCondition::RelatedMastery { skill, .. } => self.require_skill(skill)?,
                    LearnCondition::InRegion { region } => {
                        if !self.map.regions.iter().any(|r| &r.id == region) {
                            return Err(unknown("지역", &region.0));
                        }
                    }
                    LearnCondition::PassiveAtLeast { passive, level } => {
                        require_passive(passive, *level)?;
                    }
                    LearnCondition::SurvivedSkill { .. }
                    | LearnCondition::StatBaseAtLeast { .. }
                    | LearnCondition::DefeatUser { .. }
                    | LearnCondition::NearDeath { .. }
                    | LearnCondition::StatAtLeast { .. } => {}
                }
            }
        }
        Ok(())
    }

    fn require_skill(&self, id: &SkillId) -> Result<(), WorldError> {
        if self.skills.iter().any(|s| &s.id == id) {
            Ok(())
        } else {
            Err(unknown("스킬", &id.0))
        }
    }

    fn require_item(&self, id: &ItemId) -> Result<(), WorldError> {
        if self.items.iter().any(|i| &i.id == id) {
            Ok(())
        } else {
            Err(unknown("아이템", &id.0))
        }
    }
}

pub(super) fn ensure_unique<'a>(
    kind: &'static str,
    ids: impl Iterator<Item = &'a String>,
) -> Result<(), WorldError> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(WorldError::Duplicate {
                kind,
                id: id.clone(),
            });
        }
    }
    Ok(())
}

pub(super) fn unknown(kind: &'static str, id: &str) -> WorldError {
    WorldError::UnknownReference {
        kind,
        id: id.to_string(),
    }
}

fn bad_job(job: &UnitJobDef, reason: &str) -> WorldError {
    WorldError::InvalidUnitJob(format!("{}: {reason}", job.id))
}

/// 단련 요건: 정의표에 있는 ID 이고 단계가 1~5 안이다 (단계 1 은 항상 참이라 2 이상만 뜻이 있다).
fn require_passive(passive: &str, level: u32) -> Result<(), WorldError> {
    if !PASSIVES.iter().any(|def| def.id == passive) {
        return Err(unknown("단련", passive));
    }
    if !(2..=5).contains(&level) {
        return Err(WorldError::InvalidClass(format!(
            "단련 {passive}: 단계 {level} 은 2~5 여야 한다"
        )));
    }
    Ok(())
}
