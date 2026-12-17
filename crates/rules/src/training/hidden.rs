//! 숨은 점수 (design/35 §2, D-154 A): 창이 열린 정문 훈련장의 근접 타격이 쌓는 서버 전용 점수와 그 거친 단계.
//! 점수는 단계 상한·게임 하루 상한이 막고, 보이는 수련(막대·+8·일 +1)과는 별개의 풀이다. 순수 계산이다.

use living_world_domain::character::{Character, HiddenProgress, TrainingStage};

use super::source::HIDDEN_PHRASES;

/// 타격 한 번을 숨은 점수에 센 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiddenStrike {
    /// 타수만 올랐다.
    Counted,
    /// 점수가 1점 올랐다 (올린 뒤의 점수).
    Point { points: u32 },
    /// 단계 상한에 닿아 있다 (타수도 세지 않는다).
    Capped,
    /// 오늘 일 상한에 닿았다 (타수도 세지 않는다).
    DayCapped,
}

/// 창이 열린 `stage` 에서 근접 타격 한 번을 `day`(게임 날짜) 에 센다. 창·접속·무기 조건은 호출자가 이미 확인했다.
pub fn credit_hidden(character: &mut Character, stage: &TrainingStage, day: u64) -> HiddenStrike {
    let index = match character
        .hidden
        .iter()
        .position(|progress| progress.stage == stage.id)
    {
        Some(index) => index,
        None => {
            character.hidden.push(HiddenProgress {
                stage: stage.id.clone(),
                stat: stage.hidden_stat,
                points: 0,
                hits: 0,
                day,
                day_points: 0,
            });
            character.hidden.len() - 1
        }
    };
    let progress = &mut character.hidden[index];
    if progress.points >= stage.point_cap {
        return HiddenStrike::Capped;
    }
    if progress.day != day {
        progress.day = day;
        progress.day_points = 0;
    }
    if progress.day_points >= stage.daily_cap {
        return HiddenStrike::DayCapped;
    }
    progress.hits += 1;
    if progress.hits < stage.hits_per_point {
        return HiddenStrike::Counted;
    }
    progress.hits = 0;
    progress.points += 1;
    progress.day_points += 1;
    HiddenStrike::Point {
        points: progress.points,
    }
}

/// 지금 더 올릴 수 있는가 (상한·일 상한이 모두 남았다). 창 판정은 따로다.
pub fn hidden_open(character: &Character, stage: &TrainingStage, day: u64) -> bool {
    let Some(progress) = character
        .hidden
        .iter()
        .find(|progress| progress.stage == stage.id)
    else {
        return true;
    };
    progress.points < stage.point_cap
        && (progress.day != day || progress.day_points < stage.daily_cap)
}

/// 거친 5단계 (0~4): 0 은 아직 점수가 없다, 4 는 상한이다. 스냅샷에는 점수 대신 이것만 나간다.
pub fn hidden_tier(character: &Character, stage: &TrainingStage) -> u8 {
    let points = character.hidden_points(&stage.id);
    if points == 0 {
        return 0;
    }
    if points >= stage.point_cap {
        return 4;
    }
    // 1~3: 상한의 앞 3분의 1·가운데·끝 구간.
    1 + u8::try_from(points * 3 / stage.point_cap).unwrap_or(2)
}

/// 거친 단계의 문구 (수련 화면용). 범위를 넘는 값은 마지막 문구다.
pub fn hidden_phrase(tier: u8) -> &'static str {
    HIDDEN_PHRASES[usize::from(tier).min(HIDDEN_PHRASES.len() - 1)]
}

/// 의뢰 보상으로 숨은 점수를 `points` 더한다 (단계 상한까지, 하루 한도와 타수와 무관). 실제로 더해진 점수를 돌려준다.
pub fn grant_hidden(character: &mut Character, stage: &TrainingStage, points: u32) -> u32 {
    if !character
        .hidden
        .iter()
        .any(|progress| progress.stage == stage.id)
    {
        character.hidden.push(HiddenProgress {
            stage: stage.id.clone(),
            stat: stage.hidden_stat,
            points: 0,
            hits: 0,
            day: 0,
            day_points: 0,
        });
    }
    let Some(progress) = character
        .hidden
        .iter_mut()
        .find(|progress| progress.stage == stage.id)
    else {
        return 0;
    };
    let added = points.min(stage.point_cap.saturating_sub(progress.points));
    progress.points += added;
    added
}
