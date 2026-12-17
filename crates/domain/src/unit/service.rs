//! 유닛 개별 복무 기록 (design/34 D, D-147): 승급 조건이 읽는 누적 카운터. 서버가 처리한 전투·정산 이벤트만 올린다.
//! 기록이 없는 옛 저장본은 모두 0 으로 읽힌다 (저장 호환). 직업 승급이 있어도 카운터는 줄지 않는다 (누적).

use serde::{Deserialize, Serialize};

/// 유닛 한 명의 승급용 누적 기록. 기본값이면 JSON 에도 나오지 않는다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitService {
    /// 이긴 전투에 출전해 쓰러지지 않은 횟수 (도주·패배·불참은 세지 않는다).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub battles_won: u32,
    /// 급여와 식량을 정상 지급한 게임 일수 (체불·굶음이 있던 날은 세지 않는다).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub service_days: u32,
    /// 마지막으로 체불·굶음이 있던 게임 날짜 (일 번호). 없으면 이력 없음.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_lapse_day: Option<u64>,
    /// 라인 주특기 카운터: 검=근접 적중, 방패=피격, 척후=회피, 마법=MP 스킬 사용 (전투당 상한은 계산하는 쪽이 건다).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub line_count: u32,
    /// 보스 방 승리에 동행한 횟수.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub boss_fights: u32,
}

impl UnitService {
    /// 게임 하루 정산 한 번을 기록한다. `lapsed` 는 그날 체불이나 굶음이 있었는지.
    pub fn record_day(&mut self, day: u64, lapsed: bool) {
        if lapsed {
            self.last_lapse_day = Some(day);
        } else {
            self.service_days = self.service_days.saturating_add(1);
        }
    }

    /// `day` 까지 최근 `window` 게임일(오늘 포함)에 체불·굶음이 없었는가.
    pub fn lapse_free(&self, day: u64, window: u64) -> bool {
        self.last_lapse_day
            .is_none_or(|lapse| day.saturating_sub(lapse) >= window)
    }

    /// 이긴 전투 한 번을 기록한다 (`boss` 는 보스 방 승리).
    pub fn record_win(&mut self, boss: bool) {
        self.battles_won = self.battles_won.saturating_add(1);
        if boss {
            self.boss_fights = self.boss_fights.saturating_add(1);
        }
    }

    /// 주특기 카운터를 `count` 만큼 올린다.
    pub fn add_line_count(&mut self, count: u32) {
        self.line_count = self.line_count.saturating_add(count);
    }
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}
