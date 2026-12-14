//! 사건 템플릿 타입. 수치는 모두 가설이다 (open-questions 85번).

/// 사건의 크기: 지역 사건과 개인·파티 사건.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventScope {
    Region,
    Personal,
}

/// 기한이 지났는데 조건을 못 채우면.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeadlineRule {
    /// 흐지부지 끝난다 (`expired`).
    Expire,
    /// 피해가 확정된다 (`resolved` + `failure`).
    Fail,
}

/// 기여 한 단위당 진행 점수 (0 이면 그 기여는 받지 않는다).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContributionWeights {
    pub supply: u32,
    pub scout: u32,
    pub hunt: u32,
}

/// 끝난 뒤 이어지는 사건 (연쇄). 성공으로 끝나면 보통 이어지지 않는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NextEvents {
    pub on_success: Option<&'static str>,
    /// 실패·기한 만료로 끝났을 때.
    pub on_setback: Option<&'static str>,
}

/// 사건 템플릿.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventTemplate {
    pub id: &'static str,
    /// 뉴스·목록에 쓰는 짧은 제목.
    pub title: &'static str,
    pub scope: EventScope,
    /// 적대 사건이면 저레벨 시작 지역에서는 시작하지 않는다.
    pub hostile: bool,
    /// 해결 시한 (게임 시간).
    pub duration_hours: u64,
    /// 해결에 필요한 점수.
    pub goal: u32,
    pub weights: ContributionWeights,
    pub on_deadline: DeadlineRule,
    pub next: NextEvents,
    /// 활성인 동안 그 지역 위험도에 더하는 값.
    pub risk_bonus: u8,
    /// 활성인 동안 그 지역 교역로 통행이 제한되는지.
    pub trade_restricted: bool,
    /// 연쇄의 마지막 국경전이면 방어 성공/점령/휴전으로 갈린다.
    pub is_conflict: bool,
}
