use super::super::continuation::{AfterBattle, Ending, PauseReason, after_battle};

#[test]
fn a_victory_with_enough_hp_resumes() {
    assert_eq!(after_battle(Ending::Victory, 30, 100), AfterBattle::Resume);
    assert_eq!(after_battle(Ending::Victory, 100, 100), AfterBattle::Resume);
}

#[test]
fn a_victory_below_thirty_percent_hp_pauses() {
    assert_eq!(
        after_battle(Ending::Victory, 29, 100),
        AfterBattle::Pause(PauseReason::LowHp)
    );
    // 정수 비교라 경계가 정확하다: 70 의 30% 는 21.
    assert_eq!(after_battle(Ending::Victory, 21, 70), AfterBattle::Resume);
    assert_eq!(
        after_battle(Ending::Victory, 20, 70),
        AfterBattle::Pause(PauseReason::LowHp)
    );
}

#[test]
fn defeat_flee_and_draw_always_pause_whatever_the_hp() {
    for (ending, reason) in [
        (Ending::Defeat, PauseReason::Defeat),
        (Ending::Fled, PauseReason::Fled),
        (Ending::Draw, PauseReason::Draw),
    ] {
        assert_eq!(after_battle(ending, 100, 100), AfterBattle::Pause(reason));
    }
}
