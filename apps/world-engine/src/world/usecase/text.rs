//! 이벤트 서술 템플릿 (서버 고정 문장, AI 서술이 아니다).

pub(super) fn move_started(from: &str, to: &str) -> String {
    format!("{from} 을(를) 떠나 {to} (으)로 향한다.")
}

pub(super) fn point_move_started(x: f64, y: f64) -> String {
    format!("지도 위 ({x:.1}, {y:.1}) 지점으로 향한다.")
}

pub(super) fn point_move_stopped(x: f64, y: f64) -> String {
    format!("({x:.1}, {y:.1}) 지점에서 걸음을 멈췄다.")
}

pub(super) fn point_move_completed(x: f64, y: f64) -> String {
    format!("({x:.1}, {y:.1}) 지점에 도착했다.")
}

pub(super) fn move_stopped(from: &str, to: &str) -> String {
    format!("{from} 에서 {to} 로 가던 길 위에서 걸음을 멈췄다.")
}

pub(super) fn move_completed(to: &str) -> String {
    format!("{to} 에 도착했다.")
}

pub(super) fn encounter_started(name: &str) -> String {
    format!("{name} 와(과) 마주쳤다.")
}

pub(super) fn battle_started() -> String {
    "전투가 시작됐다.".to_owned()
}

pub(super) fn battle_ended() -> String {
    "전투가 끝났다.".to_owned()
}
