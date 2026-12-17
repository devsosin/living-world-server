//! NPC 의뢰 규칙 (SRV-178·424, design/08·09·35, D-106 D, open-questions 175): 의뢰 템플릿과 보상 표는 서버 상수이고,
//! 제안 조건(역할·레벨·한 번에 하나·한 번씩·쿨다운, 숨은 의뢰의 호감도 해금·앞선 의뢰, 아르바이트의 창·하루 한도)을 판정한다. AI 는 조건을 통과한 템플릿 중에서 고르고 문구만 채우며,
//! 목표·보상·장소 같은 수치는 모두 이 표에서 온다 (AI 가 만든 수치는 무시된다). 순수 함수라 I/O·시계가 없다.

use std::mem::take;

use living_world_domain::character::SECONDS_PER_DAY;
use living_world_domain::ids::NpcId;
use living_world_domain::npc::{NpcAffinity, NpcRole};
use living_world_domain::quest::QuestLog;
use living_world_domain::time::GameTime;

/// 한 번에 진행할 수 있는 의뢰 수.
pub const MAX_ACTIVE: usize = 1;

/// 거절한 NPC 가 다시 제안하기까지의 게임 시간 (초): 6시간.
pub const COOLDOWN_SECONDS: u64 = 6 * 3600;

/// 의뢰 문구(AI 가 다시 쓴 것 포함)의 글자 수 상한.
pub const MAX_OFFER_CHARS: usize = 240;

/// 아르바이트(반복 의뢰)의 하루 한도: 건수와 골드 (design/35 §3, 열린 질문 209).
pub const PART_TIME_DAILY_JOBS: u32 = 3;
pub const PART_TIME_DAILY_GOLD: u32 = 36;

/// 호감도를 쌓는 교관 하이델의 NPC ID (숨은 의뢰 해금 기준).
const HEIDEL: &str = "class_instructor";

/// 모든 선택 필드가 꺼진 기본 템플릿 (아래 표가 `..BASE` 로 덮는다).
const BASE: QuestTemplate = QuestTemplate {
    id: "",
    title: "",
    kind: QuestKind::WinBattles,
    goal: 1,
    reward_gold: 0,
    min_level: 1,
    givers: &[],
    offer: "",
    unlock: None,
    after: None,
    hidden: false,
    part_time: false,
    reward_items: &[],
    reward_hidden: 0,
    grants_affinity: false,
    reward_note: "",
};

/// 템플릿: 기존 3종과 하이델 숨은 의뢰 3단·아르바이트 3종 (design/35 §3, 가설).
pub const TEMPLATES: [QuestTemplate; 9] = [
    QuestTemplate {
        id: "patrol_beasts",
        title: "성문 밖 사냥",
        kind: QuestKind::WinBattles,
        goal: 3,
        reward_gold: 30,
        givers: &[NpcRole::Watch],
        offer: "성문 밖에 짐승이 늘었다. 전투에서 3번 이기고 오면 수고비 30골드를 주마.",
        ..BASE
    },
    QuestTemplate {
        id: "errand_post",
        title: "교역소 심부름",
        kind: QuestKind::ReachPlace("merchant_post"),
        reward_gold: 20,
        givers: &[NpcRole::Innkeeper],
        offer: "교역소에 소식을 전해 줄 사람이 없어요. 교역소까지 다녀오면 20골드를 드릴게요.",
        ..BASE
    },
    QuestTemplate {
        id: "clear_dungeon",
        title: "던전 정복",
        kind: QuestKind::ClearDungeon,
        reward_gold: 80,
        min_level: 3,
        givers: &[NpcRole::Watch, NpcRole::Merchant],
        offer: "던전의 보스를 쓰러뜨려 정복하고 오면 80골드를 내겠다.",
        ..BASE
    },
    // 하이델의 숨은 의뢰: 호감도 20·50·80 에서 열리고 앞 단계를 끝내야 한다. 창이 닫혀도 이미 연 의뢰는 끝낼 수 있다.
    QuestTemplate {
        id: "heidel_posture",
        title: "자세 교정",
        kind: QuestKind::DummyHits,
        goal: 200,
        reward_gold: 20,
        givers: &[NpcRole::ClassInstructor],
        offer: "자세가 엉망이다. 허수아비를 200번 쳐서 바로잡아 보아라. 해내면 수고비 20골드를 주마.",
        unlock: Some(Unlock {
            npc: HEIDEL,
            affinity_at_least: 20,
        }),
        hidden: true,
        reward_hidden: 2,
        ..BASE
    },
    QuestTemplate {
        id: "heidel_patrol",
        title: "첫 순찰",
        kind: QuestKind::WinBattles,
        goal: 5,
        givers: &[NpcRole::ClassInstructor],
        offer: "이제 정문 밖을 돌아볼 때가 됐다. 전투에서 5번 이기고 오면 쓸 만한 갑옷을 내주마.",
        unlock: Some(Unlock {
            npc: HEIDEL,
            affinity_at_least: 50,
        }),
        after: Some("heidel_posture"),
        hidden: true,
        reward_items: &[("leather_armor", 1)],
        reward_hidden: 3,
        ..BASE
    },
    QuestTemplate {
        id: "heidel_trial",
        title: "졸업 시험",
        kind: QuestKind::ClearDungeonAt("abandoned_mine"),
        reward_gold: 100,
        min_level: 2,
        givers: &[NpcRole::ClassInstructor],
        offer: "졸업 시험이다. 폐광의 보스를 쓰러뜨려 정복하고 오너라. 해내면 100골드와 물약, 그리고 내 제자의 이름표를 주마.",
        unlock: Some(Unlock {
            npc: HEIDEL,
            affinity_at_least: 80,
        }),
        after: Some("heidel_patrol"),
        hidden: true,
        reward_items: &[("health_potion", 3)],
        reward_hidden: 5,
        reward_note: "하이델이 제자의 이름표를 건넸다.",
        ..BASE
    },
    // 아르바이트: 창이 열린 동안에만 목록에 나오고 하루 3건·36골드까지 반복할 수 있다.
    QuestTemplate {
        id: "farm_errand",
        title: "농장 심부름",
        kind: QuestKind::ReachPlace("arden_farm"),
        reward_gold: 12,
        givers: &[NpcRole::Innkeeper],
        offer: "농장에 소식을 전해 줄 사람이 없어요. 농장까지 다녀오면 12골드를 드릴게요.",
        part_time: true,
        ..BASE
    },
    QuestTemplate {
        id: "rat_cull",
        title: "성문 밖 쥐잡이",
        kind: QuestKind::WinBattles,
        goal: 2,
        reward_gold: 15,
        givers: &[NpcRole::Watch],
        offer: "성문 밖에 쥐가 들끓는다. 전투에서 2번 이기고 오면 15골드를 주마.",
        part_time: true,
        ..BASE
    },
    QuestTemplate {
        id: "drill_assist",
        title: "훈련장 보조",
        kind: QuestKind::DummyHits,
        goal: 200,
        reward_gold: 10,
        givers: &[NpcRole::ClassInstructor],
        offer: "훈련장 정리를 거들어라. 허수아비를 200번 치면 10골드를 주마.",
        part_time: true,
        grants_affinity: true,
        ..BASE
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
    /// 그 던전을 정복한다.
    ClearDungeonAt(&'static str),
    /// 접속 중 허수아비를 친다 (design/35 §3).
    DummyHits,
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
    /// 해금 조건: 맡기는 NPC 의 호감도 (없으면 처음부터 열려 있다).
    pub unlock: Option<Unlock>,
    /// 앞서 끝내야 하는 의뢰 (연쇄).
    pub after: Option<&'static str>,
    /// 해금 전에는 `quest_ask` 선택지에 나오지 않는다 (design/35, D-155 B).
    pub hidden: bool,
    /// 아르바이트: 창이 열린 동안에만 목록에 나오고, 반복할 수 있으며, 하루 한도(`PART_TIME_DAILY_*`)가 있다.
    pub part_time: bool,
    /// 보상 아이템 (서버 표, ID·개수).
    pub reward_items: &'static [(&'static str, u32)],
    /// 보상 숨은 점수 (단계 상한 안에서, 일 상한과 무관).
    pub reward_hidden: u32,
    /// 끝내면 맡긴 NPC 의 호감도가 오른다.
    pub grants_affinity: bool,
    /// 완료 문장에 덧붙는 표시용 문구 (칭호 시스템이 없어 이름표 같은 보상은 문구뿐이다).
    pub reward_note: &'static str,
}

/// 의뢰 해금 조건: `npc` 의 호감도가 `affinity_at_least` 이상.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unlock {
    pub npc: &'static str,
    pub affinity_at_least: u32,
}

/// 의뢰 진행을 올리는 사건.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestEvent<'a> {
    BattleWon,
    Arrived(&'a str),
    /// 던전을 정복했다 (던전 ID).
    DungeonCleared(&'a str),
    /// 접속 중 허수아비를 쳤다.
    DummyHit,
}

/// 템플릿 ID 로 찾는다.
pub fn template(id: &str) -> Option<&'static QuestTemplate> {
    TEMPLATES.iter().find(|template| template.id == id)
}

/// 제안 조건이 읽는 지금의 사정.
#[derive(Debug, Clone, Copy)]
pub struct Conditions<'a> {
    pub level: u32,
    pub log: &'a QuestLog,
    pub now: GameTime,
    /// 수련 창이 열려 있는가 (아르바이트가 목록에 나오는 조건).
    pub window_open: bool,
    /// 캐릭터의 NPC 호감도 기록 (해금 판정에만 읽고 밖으로 나가지 않는다).
    pub affinity: &'a [NpcAffinity],
}

/// 그 NPC(역할)가 지금 제안할 수 있는 템플릿: 표 순서대로. 역할·레벨이 맞고, 끝내지 않았고(아르바이트는 반복 가능), 진행 중인 의뢰가 한도 안이고,
/// 그 NPC 가 쿨다운 중이 아니어야 한다. 숨은 의뢰는 호감도와 앞선 의뢰, 아르바이트는 창과 하루 한도도 본다.
pub fn eligible(
    npc: &NpcId,
    role: NpcRole,
    conditions: &Conditions<'_>,
) -> Vec<&'static QuestTemplate> {
    let log = conditions.log;
    if log.active.len() >= MAX_ACTIVE || log.cooling(npc, conditions.now) {
        return Vec::new();
    }
    TEMPLATES
        .iter()
        .filter(|template| {
            template.givers.contains(&role)
                && conditions.level >= template.min_level
                && unlocked(template, conditions)
                && if template.part_time {
                    conditions.window_open && jobs_left(log, conditions.now)
                } else {
                    !log.is_done(template.id)
                }
        })
        .collect()
}

/// 해금 조건과 앞선 의뢰를 채웠는가.
fn unlocked(template: &QuestTemplate, conditions: &Conditions<'_>) -> bool {
    template.unlock.is_none_or(|unlock| {
        affinity_of(conditions.affinity, unlock.npc) >= unlock.affinity_at_least
    }) && template
        .after
        .is_none_or(|before| conditions.log.is_done(before))
}

/// 그 NPC 의 호감도 값 (기록이 없으면 0).
fn affinity_of(records: &[NpcAffinity], npc: &str) -> u32 {
    records
        .iter()
        .find(|record| record.npc == npc)
        .map_or(0, |record| record.value)
}

/// 오늘 아르바이트를 더 할 수 있는가 (건수와 골드가 한도 안).
fn jobs_left(log: &QuestLog, now: GameTime) -> bool {
    let (count, gold) = log.part_time_today(day_of(now));
    count < PART_TIME_DAILY_JOBS && gold < PART_TIME_DAILY_GOLD
}

/// 아르바이트 한 건의 실제 골드: 표의 값이 오늘 남은 한도를 넘으면 남은 만큼만 (하루 `PART_TIME_DAILY_GOLD`).
pub fn part_time_gold(log: &QuestLog, now: GameTime, reward_gold: u32) -> u32 {
    let (_, gold) = log.part_time_today(day_of(now));
    reward_gold.min(PART_TIME_DAILY_GOLD.saturating_sub(gold))
}

/// 게임 날짜 (`게임 초 ÷ 86400`).
pub fn day_of(now: GameTime) -> u64 {
    now.0 / SECONDS_PER_DAY
}

/// 진행 중 의뢰 템플릿이 이 사건을 한 칸으로 세는가.
pub fn counts(kind: QuestKind, event: QuestEvent<'_>) -> bool {
    match (kind, event) {
        (QuestKind::WinBattles, QuestEvent::BattleWon)
        | (QuestKind::ClearDungeon, QuestEvent::DungeonCleared(_))
        | (QuestKind::DummyHits, QuestEvent::DummyHit) => true,
        (QuestKind::ClearDungeonAt(want), QuestEvent::DungeonCleared(cleared)) => want == cleared,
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
