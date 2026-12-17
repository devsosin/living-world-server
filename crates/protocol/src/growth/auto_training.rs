//! 자동 수련 계약 (design/34 C, D-145·D-149): 서버가 허수아비를 대신 치는 세션의 진행과 멈춘 이유.

use living_world_domain::stats::StatId;
use serde::{Deserialize, Serialize};

/// 자동 수련이 치는 대상: 장비한 무기가 정한다 (지팡이는 `staff_dummy`, 그 밖의 근접은 `dummy_melee`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoTrainingKind {
    /// 근접 타격 (힘).
    DummyMelee,
    /// 지팡이 타격 (지능).
    StaffDummy,
}

/// 자동 수련이 멈춘 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrainingStopReason {
    /// 클라이언트가 `stop_training` 을 보냈다.
    Manual,
    /// 스태미나가 바닥났다.
    StaminaEmpty,
    /// 훈련장이 있는 정착지를 떠났다 (던전 진입 등).
    LeftSettlement,
    /// 클라이언트 신호가 30초 넘게 없다.
    Disconnected,
    /// 칠 스탯이 지금 레벨의 수련 상한에 닿았다.
    StatCapped,
    /// 칠 스탯이 오늘(게임 날짜) 이미 +1 을 얻었다.
    DayCap,
    /// 전투가 시작됐다.
    BattleStarted,
    /// 이동이 시작됐다.
    Moving,
    /// 휴식이 시작됐다.
    Resting,
    /// 무기를 바꿔 허수아비를 칠 수 없게 됐다 (활).
    WeaponChanged,
    /// 보이는 수련이 막혔고 단계의 창도 닫혔다 (레벨이 구간을 넘었다, design/35).
    WindowClosed,
    /// 보이는 수련이 막혔고 숨은 점수도 단계 상한·일 상한에 닿았다 (design/35).
    HiddenCapped,
}

/// 스냅샷 `character.auto_training`: 켜져 있는 자동 수련 세션 (없으면 필드가 빠진다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoTrainingView {
    pub kind: AutoTrainingKind,
    /// 시작한 뒤 친 횟수.
    pub hits: u32,
    /// 시작한 뒤 +1 이 난 스탯.
    pub gained: Vec<StatId>,
}
