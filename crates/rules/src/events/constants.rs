//! 사건 수치 (가설, open-questions 85번).

/// 동시에 열려 있는(active) 사건의 상한 (사건 밀도).
pub const MAX_ACTIVE_EVENTS: usize = 3;
/// 지역 하나에 동시에 열려 있는 사건의 상한.
pub const MAX_ACTIVE_PER_REGION: usize = 1;
/// 이 위험도(포함) 이하 지역은 저레벨 시작 지역이라 적대 사건이 시작하지 않는다.
pub const PROTECTED_DANGER_MAX: u8 = 1;
/// 같은 템플릿이 끝난 뒤 다시 시작하기까지 쉬는 게임 시간.
pub const TEMPLATE_COOLDOWN_HOURS: u64 = 24;
/// 틱마다 우연 사건(교역로 폐쇄·길 위 부상자)이 일어날 확률.
pub const AMBIENT_CHANCE: f64 = 0.25;
/// 오크 분쟁 연쇄를 여는 세력.
pub const ORC_FACTION: &str = "redfang_orcs";
/// 국경전이 기한까지 안 끝났을 때 휴전으로 갈리는 최소 점수 (진행도 % - 단계 악화 × 감점).
pub const TRUCE_MIN_SCORE: i32 = 40;
/// 앞 단계를 막지 못한 횟수당 국경전 점수 감점.
pub const ESCALATION_PENALTY: i32 = 10;
/// 오크 연쇄가 경비대 습격 단계부터 옮겨 가는 왕국의 국경 지역.
pub const ORC_TARGET_REGION: &str = "north_woods";
/// 이 단계부터 사건이 `ORC_TARGET_REGION` 으로 옮겨 간다.
pub const ORC_TARGET_TEMPLATES: [&str; 3] = [
    "orc_guard_attack",
    "orc_border_pressure",
    "orc_border_conflict",
];
