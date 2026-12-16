//! NPC 의뢰 규칙 (SRV-178, design/08·09, D-106 D, open-questions 175): 의뢰 템플릿 **3종**과 보상 표는 서버 상수이고,
//! 제안 조건(역할·레벨·한 번에 하나·한 번씩·쿨다운)을 판정한다. AI 는 조건을 통과한 템플릿 중에서 고르고 문구만 채우며,
//! 목표·보상·장소 같은 수치는 모두 이 표에서 온다 (AI 가 만든 수치는 무시된다). 순수 함수라 I/O·시계가 없다.

use std::mem::take;

use living_world_domain::ids::NpcId;
use living_world_domain::npc::NpcRole;
use living_world_domain::quest::QuestLog;
use living_world_domain::time::GameTime;

/// 한 번에 진행할 수 있는 의뢰 수.
pub const MAX_ACTIVE: usize = 1;

/// 거절한 NPC 가 다시 제안하기까지의 게임 시간 (초): 6시간.
pub const COOLDOWN_SECONDS: u64 = 6 * 3600;

/// 의뢰 문구(AI 가 다시 쓴 것 포함)의 글자 수 상한.
pub const MAX_OFFER_CHARS: usize = 240;

/// 템플릿 3종 (첫 버전의 전부).
pub const TEMPLATES: [QuestTemplate; 3] = [
    QuestTemplate {
        id: "patrol_beasts",
        title: "성문 밖 사냥",
        kind: QuestKind::WinBattles,
        goal: 3,
        reward_gold: 30,
        min_level: 1,
        givers: &[NpcRole::Watch],
        offer: "성문 밖에 짐승이 늘었다. 전투에서 3번 이기고 오면 수고비 30골드를 주마.",
    },
    QuestTemplate {
        id: "errand_post",
        title: "교역소 심부름",
        kind: QuestKind::ReachPlace("merchant_post"),
        goal: 1,
        reward_gold: 20,
        min_level: 1,
        givers: &[NpcRole::Innkeeper],
        offer: "교역소에 소식을 전해 줄 사람이 없어요. 교역소까지 다녀오면 20골드를 드릴게요.",
    },
    QuestTemplate {
        id: "clear_dungeon",
        title: "던전 정복",
        kind: QuestKind::ClearDungeon,
        goal: 1,
        reward_gold: 80,
        min_level: 3,
        givers: &[NpcRole::Watch, NpcRole::Merchant],
        offer: "던전의 보스를 쓰러뜨려 정복하고 오면 80골드를 내겠다.",
    },
];

/// 의뢰의 진행 조건 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestKind {
    /// 전투에서 이긴다.
    WinBattles,
    /// 그 장소에 도착한다.
    ReachPlace(&'static str),
    /// 던전을 정복한다.
    ClearDungeon,
}

/// 의뢰 템플릿: 서버가 정한 목표와 보상.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuestTemplate {
    pub id: &'static str,
    pub title: &'static str,
    pub kind: QuestKind,
    pub goal: u32,
    pub reward_gold: u32,
    pub min_level: u32,
    /// 이 의뢰를 맡길 수 있는 NPC 역할.
    pub givers: &'static [NpcRole],
    /// 템플릿 제안 문구 (AI 가 꺼졌거나 실패했을 때의 대사). 이 안의 숫자만 AI 문구에도 쓸 수 있다.
    pub offer: &'static str,
}

/// 의뢰 진행을 올리는 사건.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestEvent<'a> {
    BattleWon,
    Arrived(&'a str),
    DungeonCleared,
}

/// 템플릿 ID 로 찾는다.
pub fn template(id: &str) -> Option<&'static QuestTemplate> {
    TEMPLATES.iter().find(|template| template.id == id)
}

/// 그 NPC(역할)가 지금 제안할 수 있는 템플릿: 표 순서대로. 역할·레벨이 맞고, 이미 끝내지 않았고, 진행 중인 의뢰가 한도 안이고,
/// 그 NPC 가 쿨다운 중이 아니어야 한다.
pub fn eligible(
    npc: &NpcId,
    role: NpcRole,
    level: u32,
    log: &QuestLog,
    now: GameTime,
) -> Vec<&'static QuestTemplate> {
    if log.active.len() >= MAX_ACTIVE || log.cooling(npc, now) {
        return Vec::new();
    }
    TEMPLATES
        .iter()
        .filter(|template| {
            template.givers.contains(&role)
                && level >= template.min_level
                && !log.is_done(template.id)
        })
        .collect()
}

/// 진행 중 의뢰 템플릿이 이 사건을 한 칸으로 세는가.
pub fn counts(kind: QuestKind, event: QuestEvent<'_>) -> bool {
    match (kind, event) {
        (QuestKind::WinBattles, QuestEvent::BattleWon)
        | (QuestKind::ClearDungeon, QuestEvent::DungeonCleared) => true,
        (QuestKind::ReachPlace(place), QuestEvent::Arrived(arrived)) => place == arrived,
        _ => false,
    }
}

/// AI 가 쓴 제안 문구가 템플릿의 사실을 바꾸지 않는가: 비어 있지 않고, 길이 상한 안이고, **템플릿에 없는 숫자가 없어야 한다**
/// (목표·보상 수치는 템플릿 문구에 있는 것만 말할 수 있다).
pub fn offer_text_ok(template: &QuestTemplate, text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MAX_OFFER_CHARS {
        return false;
    }
    let known = numbers(template.offer);
    numbers(text).iter().all(|number| known.contains(number))
}

fn numbers(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            current.push(ch);
        } else if !current.is_empty() {
            found.push(take(&mut current));
        }
    }
    if !current.is_empty() {
        found.push(current);
    }
    found
}

#[cfg(test)]
mod tests;
