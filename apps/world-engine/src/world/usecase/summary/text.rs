//! 요약 문장 템플릿.

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// 경과 게임 시간을 "1일 3시간", "5시간 30분", "40분" 처럼 쓴다. 1분 미만은 `None`.
fn elapsed(seconds: u64) -> Option<String> {
    let (days, hours, minutes) = (seconds / DAY, seconds % DAY / HOUR, seconds % HOUR / MINUTE);
    let parts: Vec<String> = [(days, "일"), (hours, "시간"), (minutes, "분")]
        .into_iter()
        .filter(|(value, _)| *value > 0)
        .map(|(value, unit)| format!("{value}{unit}"))
        .collect();
    // 날짜가 있으면 분은 생략한다.
    let keep = if days > 0 { 2 } else { 3 };
    let shown: Vec<String> = parts.into_iter().take(keep).collect();
    (!shown.is_empty()).then(|| shown.join(" "))
}

/// 요약 이벤트의 한 문장.
pub(super) fn summary(away_seconds: u64, important: usize) -> String {
    match elapsed(away_seconds) {
        Some(time) => {
            format!("자리를 비운 동안 게임 시간으로 {time}이 흘렀다. 중요한 일 {important}건.")
        }
        None => format!("자리를 비운 사이 일이 있었다. 중요한 일 {important}건."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_time_reads_naturally() {
        assert_eq!(elapsed(19_800).as_deref(), Some("5시간 30분"));
        assert_eq!(elapsed(7_200).as_deref(), Some("2시간"));
        assert_eq!(elapsed(2_400).as_deref(), Some("40분"));
        assert_eq!(
            elapsed(DAY + 3 * HOUR + 5 * MINUTE).as_deref(),
            Some("1일 3시간")
        );
        assert_eq!(elapsed(30), None);
    }
}
