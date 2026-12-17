//! 의뢰 상태 (SRV-178, design/08·09): NPC 가 맡긴 일의 진행 장부. 의뢰의 종류·목표·보상은 서버 표(`rules::quest`)가 정하고,
//! 여기에는 캐릭터가 지금 하고 있는 일과 끝낸 일, NPC 별 쿨다운만 둔다. 순수 데이터라 I/O 가 없다.

use serde::{Deserialize, Serialize};

use crate::ids::NpcId;
use crate::time::GameTime;

/// 진행 중인 의뢰 하나.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveQuest {
    /// 의뢰 템플릿 ID (`rules::quest::template`).
    pub template: String,
    /// 맡긴 NPC.
    pub npc: NpcId,
    pub progress: u32,
    pub goal: u32,
}

/// NPC 가 새 제안을 다시 하기까지의 쿨다운.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestCooldown {
    pub npc: NpcId,
    pub until: GameTime,
}

/// 아르바이트의 하루 장부: 그 게임 날짜에 끝낸 건수와 받은 골드 (하루 한도의 근거).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartTimeDay {
    pub day: u64,
    pub count: u32,
    pub gold: u32,
}

/// 캐릭터의 의뢰 장부. 저장본에 함께 저장되고 옛 저장본에는 없다.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestLog {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub active: Vec<ActiveQuest>,
    /// 끝낸 템플릿 ID (각 템플릿은 한 번만).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub done: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cooldowns: Vec<QuestCooldown>,
    /// 아르바이트의 오늘 장부 (design/35 §3). 옛 저장본에는 없다.
    #[serde(default, skip_serializing_if = "is_default_day")]
    pub part_time: PartTimeDay,
}

fn is_default_day(day: &PartTimeDay) -> bool {
    *day == PartTimeDay::default()
}

impl QuestLog {
    pub fn is_empty(&self) -> bool {
        *self == QuestLog::default()
    }

    pub fn is_done(&self, template: &str) -> bool {
        self.done.iter().any(|done| done == template)
    }

    /// 그 NPC 의 제안이 아직 쿨다운 중인가.
    pub fn cooling(&self, npc: &NpcId, now: GameTime) -> bool {
        self.cooldowns
            .iter()
            .any(|cooldown| &cooldown.npc == npc && now < cooldown.until)
    }

    /// 쿨다운을 건다 (이미 있으면 바꾼다).
    pub fn cool_down(&mut self, npc: &NpcId, until: GameTime) {
        self.cooldowns.retain(|cooldown| &cooldown.npc != npc);
        self.cooldowns.push(QuestCooldown {
            npc: npc.clone(),
            until,
        });
    }

    /// 그 게임 날짜에 끝낸 아르바이트 (건수, 골드). 다른 날짜의 장부는 0 으로 본다.
    pub fn part_time_today(&self, day: u64) -> (u32, u32) {
        if self.part_time.day == day {
            (self.part_time.count, self.part_time.gold)
        } else {
            (0, 0)
        }
    }

    /// 아르바이트 한 건을 장부에 적는다.
    pub fn record_part_time(&mut self, day: u64, gold: u32) {
        let (count, total) = self.part_time_today(day);
        self.part_time = PartTimeDay {
            day,
            count: count + 1,
            gold: total.saturating_add(gold),
        };
    }

    /// 의뢰를 맡는다.
    pub fn accept(&mut self, template: &str, npc: &NpcId, goal: u32) {
        self.active.push(ActiveQuest {
            template: template.to_owned(),
            npc: npc.clone(),
            progress: 0,
            goal,
        });
    }

    /// `counts` 가 참인 진행 중 의뢰를 한 칸씩 나아가게 한다. 돌려주는 값은 (템플릿 ID, 진행, 목표, 끝났는가) 목록이고,
    /// 끝난 의뢰는 진행 중에서 빠지고 `done` 에 들어간다 (`repeatable` 이 참인 템플릿은 `done` 에 넣지 않아 다시 맡을 수 있다).
    pub fn advance(
        &mut self,
        counts: impl Fn(&ActiveQuest) -> bool,
        repeatable: impl Fn(&str) -> bool,
    ) -> Vec<(String, u32, u32, bool)> {
        let mut moved = Vec::new();
        for quest in self.active.iter_mut().filter(|quest| counts(quest)) {
            quest.progress = (quest.progress + 1).min(quest.goal);
            moved.push((
                quest.template.clone(),
                quest.progress,
                quest.goal,
                quest.progress >= quest.goal,
            ));
        }
        for (template, _, _, finished) in &moved {
            if *finished {
                self.active.retain(|quest| &quest.template != template);
                if !repeatable(template) {
                    self.done.push(template.clone());
                }
            }
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn npc() -> NpcId {
        NpcId::new("gate_captain")
    }

    #[test]
    fn progress_stops_at_the_goal_and_a_finished_quest_moves_to_done() {
        let mut log = QuestLog::default();
        assert!(log.is_empty());
        log.accept("patrol_beasts", &npc(), 2);
        let first = log.advance(|_| true, |_| false);
        assert_eq!(first, vec![("patrol_beasts".to_owned(), 1, 2, false)]);
        let second = log.advance(|_| true, |_| false);
        assert_eq!(second, vec![("patrol_beasts".to_owned(), 2, 2, true)]);
        assert!(log.active.is_empty() && log.is_done("patrol_beasts"));
        assert!(log.advance(|_| true, |_| false).is_empty());
    }

    #[test]
    fn a_cooldown_blocks_only_that_npc_until_the_time_passes() {
        let mut log = QuestLog::default();
        log.cool_down(&npc(), GameTime(100));
        assert!(log.cooling(&npc(), GameTime(99)));
        assert!(!log.cooling(&npc(), GameTime(100)));
        assert!(!log.cooling(&NpcId::new("other"), GameTime(0)));
        log.cool_down(&npc(), GameTime(500));
        assert_eq!(log.cooldowns.len(), 1);
    }
}
