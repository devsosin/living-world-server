//! NPC 호감도 규칙 (design/35 §3, D-155 B): 창이 열린 단계 장소의 허수아비 타격·아르바이트 완료·첫 대화가 호감도를 올린다.
//! 값은 서버 전용이고 구간(`AffinityBand`)이 바뀔 때만 밖에 알린다. 내려가지 않고 100 을 넘지 않는다. 순수 계산이다.

use living_world_domain::character::{Character, StageAffinity, TrainingStage};
use living_world_domain::npc::{AFFINITY_MAX, AffinityBand, NpcAffinity};

/// 구간이 바뀐 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BandChange {
    pub from: AffinityBand,
    pub to: AffinityBand,
}

/// 그 NPC 의 구간 (기록이 없으면 낯선 사이).
pub fn band_of(character: &Character, npc: &str) -> AffinityBand {
    character
        .affinity
        .iter()
        .find(|record| record.npc == npc)
        .map_or(AffinityBand::Stranger, NpcAffinity::band)
}

/// 이 NPC 의 호감도를 쌓는 단계.
pub fn stage_of<'a>(stages: &'a [TrainingStage], npc: &str) -> Option<&'a TrainingStage> {
    stages.iter().find(|stage| stage.affinity.npc == npc)
}

/// 창이 열린 단계 장소의 허수아비 타격 한 번 (`day` 는 게임 날짜). 규칙 수만큼 쌓이면 +1, 하루 한도까지.
pub fn credit_hit(
    character: &mut Character,
    stage: &TrainingStage,
    day: u64,
) -> Option<BandChange> {
    let rule = &stage.affinity;
    let record = record_mut(character, &rule.npc, day);
    if record.hit_gain >= rule.hit_day_cap {
        return None;
    }
    record.hits += 1;
    if record.hits < rule.hits_per_point {
        return None;
    }
    record.hits = 0;
    record.hit_gain += 1;
    raise(record, 1)
}

/// 창이 열린 동안 받은 아르바이트 완료 (`+job_gain`, 하루 `job_day_cap` 까지: 남은 몫만큼만 오른다).
pub fn credit_job(
    character: &mut Character,
    stage: &TrainingStage,
    day: u64,
) -> Option<BandChange> {
    let rule = &stage.affinity;
    let record = record_mut(character, &rule.npc, day);
    let room = rule.job_day_cap.saturating_sub(record.job_gain);
    let amount = rule.job_gain.min(room);
    record.job_gain += amount;
    raise(record, amount)
}

/// 처음 대화 (한 번만, 창과 무관).
pub fn credit_first_talk(
    character: &mut Character,
    rule: &StageAffinity,
    day: u64,
) -> Option<BandChange> {
    let record = record_mut(character, &rule.npc, day);
    if record.talked {
        return None;
    }
    record.talked = true;
    raise(record, rule.first_talk)
}

/// 숨은 의뢰의 해금 조건: 호감도가 `at_least` 이상인가. 값은 밖으로 나가지 않고 판정만 한다.
pub fn at_least(character: &Character, npc: &str, at_least: u32) -> bool {
    character
        .affinity
        .iter()
        .find(|record| record.npc == npc)
        .is_some_and(|record| record.value >= at_least)
}

fn record_mut<'a>(character: &'a mut Character, npc: &str, day: u64) -> &'a mut NpcAffinity {
    let index = character
        .affinity
        .iter()
        .position(|record| record.npc == npc)
        .unwrap_or_else(|| {
            character.affinity.push(NpcAffinity::new(npc));
            character.affinity.len() - 1
        });
    let record = &mut character.affinity[index];
    record.roll_day(day);
    record
}

fn raise(record: &mut NpcAffinity, amount: u32) -> Option<BandChange> {
    let from = record.band();
    record.value = record.value.saturating_add(amount).min(AFFINITY_MAX);
    let to = record.band();
    (from != to).then_some(BandChange { from, to })
}

#[cfg(test)]
mod tests;
