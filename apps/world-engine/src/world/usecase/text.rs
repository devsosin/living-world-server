//! 이벤트 서술 템플릿 (서버 고정 문장, AI 서술이 아니다).

pub(super) fn move_started(from: &str, to: &str) -> String {
    format!("{from} 을(를) 떠나 {to} (으)로 향한다.")
}

pub(super) fn move_stopped(from: &str, to: &str) -> String {
    format!("{from} 에서 {to} 로 가던 길 위에서 걸음을 멈췄다.")
}
