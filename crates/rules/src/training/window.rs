//! 수련 창 판정 (design/35, D-153 A): 창은 단계 장소에 있고 레벨이 구간 안일 때 열리고, 닫는 것은 레벨 구간뿐이다.

use living_world_domain::character::TrainingStage;

/// 지금 캐릭터에게 보이는 수련 창.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrainingWindow<'a> {
    pub stage: &'a TrainingStage,
    /// 지금 열려 있는가 (단계 장소에 있고 레벨이 구간 안).
    pub open: bool,
}

/// 보여 줄 창: 지금 장소를 받는 단계, 없으면 레벨이 구간 안인 단계, 없으면 첫 단계 (단계가 없으면 `None`).
/// `location` 은 정착지에 멈춰 있을 때의 장소 ID 다 (이동·던전 중이면 `None`).
pub fn window_at<'a>(
    stages: &'a [TrainingStage],
    location: Option<&str>,
    level: u32,
) -> Option<TrainingWindow<'a>> {
    let here = location.and_then(|id| stages.iter().find(|stage| stage.serves(id)));
    let stage = here
        .or_else(|| stages.iter().find(|stage| stage.contains_level(level)))
        .or_else(|| stages.first())?;
    Some(TrainingWindow {
        stage,
        open: location.is_some_and(|id| stage.is_open(id, level)),
    })
}

/// 지금 장소에서 열려 있는 단계 (숨은 점수·호감도가 오를 수 있는 곳).
pub fn open_stage<'a>(
    stages: &'a [TrainingStage],
    location: Option<&str>,
    level: u32,
) -> Option<&'a TrainingStage> {
    let location = location?;
    stages.iter().find(|stage| stage.is_open(location, level))
}

/// 레벨이 `before` 에서 `after` 로 오르며 이 단계의 창이 레벨 구간으로 닫혔는가 (이벤트 `training_window_closed`).
pub fn closed_by_level(stage: &TrainingStage, before: u32, after: u32) -> bool {
    before <= stage.level_max && after > stage.level_max
}
