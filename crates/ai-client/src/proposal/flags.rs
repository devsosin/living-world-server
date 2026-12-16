//! 세력별 `ai_chief` 플래그 (D-107): 환경변수 `AI_CHIEF_FACTIONS`(쉼표로 나눈 세력 ID). 기본은 비어 있어 모든 세력이
//! 규칙 정책을 쓴다. world-engine(제안 수용)과 ai-worker(제안 요청)가 같은 값을 읽는다.

/// 환경변수 키.
pub const AI_CHIEF_FACTIONS_KEY: &str = "AI_CHIEF_FACTIONS";

/// 켠 세력 ID 목록 (공백·빈 항목·중복은 버린다).
pub fn ai_chief_factions(lookup: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let mut factions: Vec<String> = Vec::new();
    for id in lookup(AI_CHIEF_FACTIONS_KEY)
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        if !factions.iter().any(|known| known == id) {
            factions.push(id.to_owned());
        }
    }
    factions
}
