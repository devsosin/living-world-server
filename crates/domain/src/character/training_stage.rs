//! 수련 단계 (design/35, G-3 단계 한정 수련): 특정 장소·레벨 구간에서만 열리는 수련 창의 정의. 시드 `catalog/seed/training_stages.json`.
//!
//! 창은 캐릭터가 단계 장소에 있고 레벨이 구간 안일 때 열려 있다 (D-153 A: 닫는 것은 레벨 구간뿐이다).

use serde::{Deserialize, Serialize};

use crate::stats::StatId;

/// 수련 단계 하나.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrainingStage {
    pub id: String,
    /// 창이 열리는 장소 ID (정착지).
    pub locations: Vec<String>,
    /// 레벨 구간 (양끝 포함).
    pub level_min: u32,
    pub level_max: u32,
    /// 숨은 점수가 올리는 스탯 (design/35 §2, 단계 1 은 힘).
    pub hidden_stat: StatId,
    /// 숨은 점수 단계 상한 (가설 40).
    pub point_cap: u32,
    /// 게임 하루에 얻는 숨은 점수 상한 (가설 +20).
    pub daily_cap: u32,
    /// 근접 타격 몇 번이 숨은 점수 1점인가 (가설 25).
    pub hits_per_point: u32,
    /// 이 단계가 호감도를 쌓는 NPC 와 증가 규칙 (design/35 §3).
    pub affinity: StageAffinity,
}

/// 단계의 NPC 호감도 규칙 (가설): 타격 `hits_per_point`타마다 +1(하루 `hit_day_cap`까지), 아르바이트 +`job_gain`(하루 `job_day_cap`까지), 첫 대화 +`first_talk`(한 번).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageAffinity {
    /// 호감도를 쌓는 NPC ID (교관 하이델).
    pub npc: String,
    pub hits_per_point: u32,
    pub hit_day_cap: u32,
    pub job_gain: u32,
    pub job_day_cap: u32,
    pub first_talk: u32,
}

impl TrainingStage {
    /// 이 장소가 단계의 장소인가.
    pub fn serves(&self, location: &str) -> bool {
        self.locations.iter().any(|id| id == location)
    }

    /// 이 레벨이 구간 안인가.
    pub fn contains_level(&self, level: u32) -> bool {
        (self.level_min..=self.level_max).contains(&level)
    }

    /// 창이 열려 있는가: 단계 장소에 있고 레벨이 구간 안이다.
    pub fn is_open(&self, location: &str, level: u32) -> bool {
        self.serves(location) && self.contains_level(level)
    }
}
