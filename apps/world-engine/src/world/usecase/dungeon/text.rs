//! 던전 서버 템플릿 문장 (AI 서술이 아니다).

pub(super) fn entered(dungeon: &str) -> String {
    format!("{dungeon}에 들어섰다.")
}

pub(super) fn left(dungeon: &str) -> String {
    format!("{dungeon}에서 물러났다.")
}

pub(super) fn looted() -> String {
    "상자를 열어 안을 살폈다.".to_owned()
}

pub(super) fn trap_disarmed() -> String {
    "함정을 풀었다.".to_owned()
}

pub(super) fn trap_failed(damage: u32) -> String {
    if damage == 0 {
        "함정을 풀지 못했지만 다치지는 않았다.".to_owned()
    } else {
        format!("함정을 풀지 못해 HP {damage} 를 잃었다.")
    }
}

pub(super) fn trap_ignored() -> String {
    "함정을 건드리지 않고 지나갔다.".to_owned()
}

pub(super) fn rested(hp: u32, mp: u32) -> String {
    format!("잠시 숨을 골랐다. HP +{hp}, MP +{mp}.")
}

pub(super) fn rest_spent() -> String {
    "이미 한 번 쉰 자리다. 그냥 지나간다.".to_owned()
}

pub(super) fn path_label(index: usize, hint: &str) -> String {
    format!("{}번째 길: {hint}", index + 1)
}
