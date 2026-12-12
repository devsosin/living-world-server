//! 정책 데이터 타입. 유닛별 우선순위 편집(option C)은 이 값을 유닛마다 바꿔 끼우는 것으로 확장한다.

/// 공격 대상을 고르는 규칙.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetRule {
    /// 가장 가까운 살아 있는 적.
    Nearest,
    /// 현재 HP 가 가장 적은 적 (같으면 가까운 쪽).
    LowestHp,
    /// 플레이어 캐릭터에게 가장 가까운 적 (플레이어를 위협하는 적).
    Threat,
}

/// 유닛 하나의 자동 행동 정책. 전술 프리셋 → 정책 매핑은 `presets.rs`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoPolicy {
    pub target: TargetRule,
    /// 남은 HP 비율이 이 값 미만이면 가장 가까운 맵 가장자리로 물러난다.
    pub retreat_below: f64,
    /// 대상이 이 거리 안에 들어올 때만 다가간다. `None` 이면 항상 다가간다.
    pub engage_distance: Option<f64>,
    /// 아군 유닛 전용: 플레이어 캐릭터 HP 비율이 이 값 미만이면 `Threat` 규칙으로 대상을 바꾼다.
    pub protect_player_below: Option<f64>,
}
