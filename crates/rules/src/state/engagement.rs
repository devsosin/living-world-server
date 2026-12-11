//! 전투 참여 여부.

/// 캐릭터가 전투 중인지. 엔진이 전투 세션에서 계산해 넘긴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engagement {
    /// 전투 밖.
    Free,
    /// 전투 중: 월드 위치는 잠금이고 이동은 거부된다 (04 문서 전투 시간 정책).
    InCombat,
}
