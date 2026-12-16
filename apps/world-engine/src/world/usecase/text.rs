//! 이벤트 서술 템플릿 (서버 고정 문장, AI 서술이 아니다). 문체는 해라체 과거형.

use living_world_protocol::{BattlePlace, RestEndReason};
use living_world_rules::movement::PauseReason;
use living_world_rules::recovery::RestPlace;

use super::josa::{attach, wa_gwa};
use super::place;

/// 이동 시작·취소·재개·재지정 이벤트의 `text`: 플레이 로그에 줄을 남기지 않는다는 뜻의 빈 문자열.
/// 이벤트(와 지도용 상태)는 그대로 가고 클라이언트는 빈 `text` 를 로그에 그리지 않는다.
pub(super) const NO_LOG_LINE: &str = "";

pub(super) fn point_move_completed(place: &str) -> String {
    format!("{place}에 도착했다.")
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

pub(super) fn battle_started(notables: &[String], place: Option<&BattlePlace>) -> String {
    let mut text = "전투가 시작됐다.".to_owned();
    if let Some(place) = place {
        text.push_str(&format!("\n{}", place::line(place)));
    }
    if !notables.is_empty() {
        text.push_str(&format!("\n특이한 개체: {}", notables.join(", ")));
    }
    text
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
    fn arrival_sentences() {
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
            point_move_completed("아르덴 성문 근처"),
            "아르덴 성문 근처에 도착했다."
        );
    }
}
