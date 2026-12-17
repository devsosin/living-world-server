//! 수련 규칙 (design/33 "수련", D-129 A): 활동이 스탯 막대를 채우고, 막대가 차면 그 스탯이 영구 +1 이다. 순수 계산이다.
//!
//! 어뷰징 방지는 여기서 한 곳에 모은다: 체감(`T × (1 + n ÷ 4)`), 스탯별 상한 `min(8, 1 + 레벨 ÷ 10)`,
//! 스탯마다 게임 하루 +1, 활동별 전투당 상한(호출자가 `*_BATTLE_CAP` 으로 자른다). 서버가 처리한 사건만 넣는다.

mod credit;
mod hidden;
mod source;
mod view;
mod window;

pub use credit::{Trained, credit, level_cap, required};
pub use hidden::{
    HiddenStrike, credit_hidden, grant_hidden, hidden_open, hidden_phrase, hidden_tier,
};
pub use living_world_domain::character::TrainingStage;
pub use living_world_domain::character::{
    PROGRESS_SCALE, TrainingDef, TrainingSource, training_def,
};
pub use source::{HIDDEN_PHRASES, STAT_TRAINING_CAP};
pub use view::{TrainingRow, training_rows};
pub use window::{TrainingWindow, closed_by_level, open_stage, window_at};

#[cfg(test)]
mod tests;
