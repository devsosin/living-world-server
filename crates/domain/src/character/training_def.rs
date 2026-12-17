//! 수련 활동표의 행 (design/33 "수련", #404): 활동 하나가 어느 스탯 막대를 얼마나 채우는가. 시드 `catalog/seed/training.json`.
//!
//! 수련 진행은 막대 양(`PROGRESS_SCALE`)으로 저장돼 임계 `threshold` 를 바꿔도 진행이 비율로 이어진다.
//! `locations` 는 수련 **출처의 장소 제한**이다 (비면 어디서나): 단계·지역으로 갈리는 출처(design/34 G-3)를 얹는 자리다.
//! 단련(passive) 정의는 전투 능력치를 바꿔 규칙 버전에 묶이므로 이 표에 두지 않는다.

use serde::{Deserialize, Serialize};

use crate::stats::StatId;

/// 막대 한 칸의 크기: 기본 임계 `T`(활동 횟수)로 나누어떨어지게 잡았다 (6000 = lcm(60,80,100,150,200,500,600,1200) 의 60 배).
pub const PROGRESS_SCALE: u64 = 360_000;

/// 수련을 올리는 활동.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrainingSource {
    /// 허수아비 근접 타격.
    DummyMelee,
    /// 허수아비에 지팡이 타격.
    StaffDummy,
    /// 실전 근접 적중.
    MeleeHit,
    /// 걷기·달리기 가중 게임 초.
    MovingSecond,
    /// 실제 피해를 입은 피격.
    HitTaken,
    /// 적 공격이 빗나감.
    Evade,
    /// 달린 게임 초 (달리기 시간만).
    RunningSecond,
    /// MP 를 쓴 스킬 사용.
    MpSkill,
}

impl TrainingSource {
    /// 모든 출처 (시드는 출처마다 행 하나).
    pub const ALL: [TrainingSource; 8] = [
        TrainingSource::DummyMelee,
        TrainingSource::StaffDummy,
        TrainingSource::MeleeHit,
        TrainingSource::MovingSecond,
        TrainingSource::HitTaken,
        TrainingSource::Evade,
        TrainingSource::RunningSecond,
        TrainingSource::MpSkill,
    ];
}

/// 수련 활동표의 행 하나.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrainingDef {
    pub id: TrainingSource,
    /// 채우는 스탯.
    pub stat: StatId,
    /// 첫 +1 에 필요한 횟수 `T` (걷기·달리기는 게임 초).
    pub threshold: u64,
    /// 전투 한 번에 반영하는 상한 (전투 활동만, 없으면 제한 없음).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle_cap: Option<u32>,
    /// 이 출처가 열리는 장소 ID (비면 어디서나, 장소 제한을 쓰는 출처는 허수아비류).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub locations: Vec<String>,
}

impl TrainingDef {
    /// 한 번(걷기·달리기는 1 게임 초)이 채우는 막대 양 = `PROGRESS_SCALE ÷ T`.
    pub fn unit(&self) -> u64 {
        PROGRESS_SCALE.checked_div(self.threshold).unwrap_or(0)
    }

    /// 이 장소에서 열리는가.
    pub fn open_at(&self, location: &str) -> bool {
        self.locations.is_empty() || self.locations.iter().any(|id| id == location)
    }
}

/// 출처로 행을 찾는다.
pub fn training_def(defs: &[TrainingDef], source: TrainingSource) -> Option<&TrainingDef> {
    defs.iter().find(|def| def.id == source)
}
