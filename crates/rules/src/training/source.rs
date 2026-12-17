//! 수련 활동표: 활동 하나가 어느 스탯 막대를 얼마나 채우는가 (가설, 시뮬레이션 보정 대상).

use living_world_domain::stats::StatId;

/// 막대 한 칸의 크기: 기본 임계 `T`(활동 횟수)로 나누어떨어지게 잡았다 (6000 = lcm(60,80,100,150,200,500,600,1200) 의 60 배).
/// 한 활동의 한 번(또는 걷기·달리기 1초)이 채우는 양이 정수가 되게 한다.
pub const PROGRESS_SCALE: u64 = 360_000;

/// 스탯별 수련 상한 (+8).
pub const STAT_TRAINING_CAP: u32 = 8;

/// 전투당 회피 반영 상한 (민첩).
pub const EVADE_BATTLE_CAP: u32 = 20;

/// 전투당 MP 스킬 사용 반영 상한 (지능).
pub const MP_SKILL_BATTLE_CAP: u32 = 15;

/// 수련을 올리는 활동.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrainingSource {
    /// 허수아비 근접 타격 (힘, T = 100타).
    DummyMelee,
    /// 허수아비에 지팡이 타격 (지능, T = 60회).
    StaffDummy,
    /// 실전 근접 적중 (힘, T = 500적중).
    MeleeHit,
    /// 걷기·달리기 가중 게임 초 (체력, T = 1200분, 일 상한 12시간은 걷기 단련과 같다).
    MovingSecond,
    /// 실제 피해를 입은 피격 (체력, T = 200회, 전투당 30회).
    HitTaken,
    /// 적 공격이 빗나감 (민첩, T = 150회, 전투당 20회).
    Evade,
    /// 달린 게임 초 (민첩, T = 600분, 달리기 시간만).
    RunningSecond,
    /// MP 를 쓴 스킬 사용 (지능, T = 80회, 전투당 15회).
    MpSkill,
}

impl TrainingSource {
    /// 채우는 스탯.
    pub fn stat(self) -> StatId {
        match self {
            TrainingSource::DummyMelee | TrainingSource::MeleeHit => StatId::Str,
            TrainingSource::MovingSecond | TrainingSource::HitTaken => StatId::Vit,
            TrainingSource::Evade | TrainingSource::RunningSecond => StatId::Agi,
            TrainingSource::MpSkill | TrainingSource::StaffDummy => StatId::Int,
        }
    }

    /// 한 번(걷기·달리기는 1 게임 초)이 채우는 막대 양 = `PROGRESS_SCALE ÷ (T × 단위당 횟수)`.
    pub fn unit(self) -> u64 {
        match self {
            TrainingSource::DummyMelee => PROGRESS_SCALE / 100,
            TrainingSource::StaffDummy => PROGRESS_SCALE / 60,
            TrainingSource::MeleeHit => PROGRESS_SCALE / 500,
            TrainingSource::MovingSecond => PROGRESS_SCALE / (1_200 * 60),
            TrainingSource::HitTaken => PROGRESS_SCALE / 200,
            TrainingSource::Evade => PROGRESS_SCALE / 150,
            TrainingSource::RunningSecond => PROGRESS_SCALE / (600 * 60),
            TrainingSource::MpSkill => PROGRESS_SCALE / 80,
        }
    }
}
