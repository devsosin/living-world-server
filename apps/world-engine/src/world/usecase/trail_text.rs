//! 흔적 조사의 서버 템플릿 문장 (D-013 방식: 근거 있는 문장만).

use living_world_domain::map::Bearing;

use super::josa::{attach, eul_reul};

/// 체인 흔적에서 단서를 얻었다. `hint` 는 다음 지점의 (방위, 반올림한 km).
pub(super) fn clue_found(
    label: &str,
    clues: u32,
    needed: u32,
    hint: Option<(Bearing, f64)>,
) -> String {
    let head = format!(
        "{} 살폈다. 단서를 얻었다 ({clues}/{needed}).",
        attach(label, eul_reul)
    );
    match hint {
        Some((bearing, km)) => format!(
            "{head} 흔적은 {}쪽 {km:.0}km 어딘가로 이어진다.",
            bearing.korean()
        ),
        None => format!("{head} 흔적을 끝까지 따라갔다."),
    }
}

/// 체인에 속하지 않는 흔적.
pub(super) fn plain_sign(label: &str) -> String {
    format!(
        "{} 살폈지만 평범한 짐승의 흔적일 뿐이다.",
        attach(label, eul_reul)
    )
}

/// 탐색 게이지 2: 방향 없는 막연한 느낌.
pub(super) fn exploration_vague() -> String {
    "누군가 다닌 흔적이 이 근처에 있는 듯하다.".to_owned()
}

/// 탐색 게이지 4: 가장 가까운 미발견 체인의 방위 (거리는 말하지 않는다).
pub(super) fn exploration_bearing(bearing: Bearing) -> String {
    format!(
        "{}쪽 어딘가에 누군가 다닌 흔적이 있는 듯하다.",
        bearing.korean()
    )
}

/// 탐색 게이지 6: 체인 첫 지점이 눈에 띈다.
pub(super) fn exploration_exposed() -> String {
    "바닥에서 낯선 발자국이 눈에 띈다.".to_owned()
}
