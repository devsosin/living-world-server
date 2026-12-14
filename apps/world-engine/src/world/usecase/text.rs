//! 이벤트 서술 템플릿 (서버 고정 문장, AI 서술이 아니다). 문체는 해라체 과거형.

use super::josa::{attach, eul_reul, euro, wa_gwa};

pub(super) fn move_started(from: &str, to: &str) -> String {
    format!(
        "{} 떠나 {} 향한다.",
        attach(from, eul_reul),
        attach(to, euro)
    )
}

/// `place` 는 [`super::view::point_phrase`] 의 지점 표현이다.
pub(super) fn point_move_started(place: &str) -> String {
    format!("{} 향한다.", attach(place, euro))
}

pub(super) fn point_move_stopped(place: &str) -> String {
    format!("{place}에서 걸음을 멈췄다.")
}

pub(super) fn point_move_completed(place: &str) -> String {
    format!("{place}에 도착했다.")
}

pub(super) fn move_stopped(from: &str, to: &str) -> String {
    format!(
        "{from}에서 {} 가던 길 위에서 걸음을 멈췄다.",
        attach(to, euro)
    )
}

pub(super) fn move_completed(to: &str) -> String {
    format!("{to}에 도착했다.")
}

pub(super) fn encounter_started(name: &str) -> String {
    format!("{} 마주쳤다.", attach(name, wa_gwa))
}

pub(super) fn roamer_met(name: &str) -> String {
    format!("{} 마주쳐 인사를 나눴다.", attach(name, wa_gwa))
}

pub(super) fn battle_started() -> String {
    "전투가 시작됐다.".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_sentences_resolve_particles() {
        assert_eq!(
            move_started("성문", "북쪽 숲"),
            "성문을 떠나 북쪽 숲으로 향한다."
        );
        assert_eq!(move_started("마을", "성문"), "마을을 떠나 성문으로 향한다.");
        assert_eq!(
            move_stopped("성문", "마을"),
            "성문에서 마을로 가던 길 위에서 걸음을 멈췄다."
        );
        assert_eq!(move_completed("성문"), "성문에 도착했다.");
    }

    #[test]
    fn encounter_uses_with_particle() {
        assert_eq!(encounter_started("고블린"), "고블린과 마주쳤다.");
        assert_eq!(encounter_started("늑대"), "늑대와 마주쳤다.");
    }

    #[test]
    fn point_sentences_use_the_place_phrase() {
        assert_eq!(
            point_move_started("아르덴 성문 북동쪽 3km 지점"),
            "아르덴 성문 북동쪽 3km 지점으로 향한다."
        );
        assert_eq!(
            point_move_started("아르덴 성문 근처"),
            "아르덴 성문 근처로 향한다."
        );
        assert_eq!(
            point_move_stopped("아르덴 성문 근처"),
            "아르덴 성문 근처에서 걸음을 멈췄다."
        );
        assert_eq!(
            point_move_completed("아르덴 성문 근처"),
            "아르덴 성문 근처에 도착했다."
        );
    }
}
