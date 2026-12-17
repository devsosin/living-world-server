//! 수련 상수. 활동표(출처별 스탯·임계·전투 상한)는 시드 `catalog/seed/training.json` 이 정한다 (`domain::character::TrainingDef`).

/// 스탯별 수련 상한 (+8).
pub const STAT_TRAINING_CAP: u32 = 8;

/// 숨은 단련의 거친 5단계 문구 (design/35, 단계 0~4). 힘을 쌓는 허수아비 수련의 말이다.
pub const HIDDEN_PHRASES: [&str; 5] = [
    "자루가 손에 익지 않았다",
    "손바닥에 굳은살이 박이기 시작했다",
    "휘두르는 팔에 힘이 실린다",
    "자세가 몸에 배었다",
    "눈감고도 휘두른다",
];
