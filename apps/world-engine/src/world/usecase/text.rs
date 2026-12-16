//! 이벤트 서술 템플릿 (서버 고정 문장, AI 서술이 아니다). 문체는 해라체 과거형.

use living_world_protocol::RestEndReason;
use living_world_rules::movement::PauseReason;
use living_world_rules::recovery::RestPlace;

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

/// 이동 중 목적지를 바꿨다 (`place` 는 지점 표현).
pub(super) fn move_redirected(place: &str) -> String {
    format!("목적지를 바꿔 {} 향한다.", attach(place, euro))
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

pub(super) fn battle_started(notables: &[String]) -> String {
    if notables.is_empty() {
        return "전투가 시작됐다.".to_owned();
    }
    format!("전투가 시작됐다.\n특이한 개체: {}", notables.join(", "))
}

/// 전투 뒤 자동으로 이어 가는 이동의 서술 (`started` 는 `move_started` 의 문장).
pub(super) fn move_resumed(started: &str) -> String {
    format!("싸움을 마치고 다시 길을 나선다. {started}")
}

pub(super) fn move_paused(reason: PauseReason) -> String {
    let cause = match reason {
        PauseReason::Defeat => "패배해서",
        PauseReason::Fled => "도망쳐 나와서",
        PauseReason::Draw => "승부가 나지 않아서",
        PauseReason::LowHp => "체력이 너무 낮아서",
    };
    format!("{cause} 이동을 멈췄다. 이어 갈지, 쉴지 고른다.")
}

pub(super) fn rest_started(place: RestPlace) -> String {
    match place {
        RestPlace::Settlement => "안전한 거점에서 숨을 돌리며 쉬기 시작했다.".to_owned(),
        RestPlace::Field => "길가에 자리를 잡고 쉬기 시작했다.".to_owned(),
    }
}

pub(super) fn rest_ended(reason: RestEndReason) -> String {
    match reason {
        RestEndReason::Completed => "충분히 쉬었다. 몸이 가벼워졌다.",
        RestEndReason::Moved => "쉬던 것을 멈추고 길을 나섰다.",
        RestEndReason::Battle => "쉬던 중 싸움이 벌어졌다.",
    }
    .to_owned()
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
