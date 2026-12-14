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
