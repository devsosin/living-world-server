//! 활동 이벤트 처리 한 곳 (design/33): 서버가 확정한 활동(이동 시간·적중·피격·회피·MP 스킬·허수아비 타격)을 받아
//! 단련 카운터(#357)와 수련 막대(#364, 스탯 +1)를 **각각** 올리고, 단계·스탯이 오른 것을 이벤트로 돌려준다.
//! 클라이언트·AI 는 카운터를 바꾸지 못한다. 부대 유닛의 행동은 이 길로 들어오지 않는다(플레이어 캐릭터의 활동만).
//! 재시작 따라잡기 중(`catching_up`)에는 수련을 올리지 않는다.
//! **접속 중의 활동만 센다** (design/34 D-144): 전투 활동은 접속 중에 끝난 전투만, 이동은 접속 구간과 겹친 시간만 센다.
//! 허수아비 타격은 요청·자동 수련 틱이 접속을 이미 확인하고 부른다.

use living_world_domain::attributes::{AttributeChange, AttributeEntry};
use living_world_domain::character::SECONDS_PER_DAY;
use living_world_domain::item::WeaponType;
use living_world_domain::time::GameTime;
use living_world_protocol::{EventBody, StateVersion};
use living_world_rules::attributes::attribute_entries;
use living_world_rules::passive::{self, PassiveUp};
use living_world_rules::skill::proficiency_bonus;
use living_world_rules::training::{
    self, Trained, TrainingSource, credit_hidden, open_stage, training_def,
};

use super::{affinity, quest, skill_text, stage, stats};
use crate::world::types::WorldState;
/// 서버가 확정한 활동 하나.
#[derive(Debug, Clone, Copy)]
pub(super) enum Activity {
    /// 이동이 끝났다: `at` 까지 걸은·달린 게임 초.
    Walked {
        at: GameTime,
        walk_seconds: u64,
        run_seconds: u64,
    },
    /// 한 전투에서 실제 피해를 입은 횟수.
    HitsTaken { hits: u32 },
    /// 장착한 무기 계열로 적중한 횟수 (공격·스킬 적중 합, 무기 숙련).
    WeaponHits { weapon: WeaponType, hits: u32 },
    /// 일반 공격 적중 횟수 (실전 근접이면 힘 수련): `weapon` 이 없으면 맨손이다.
    BasicHits {
        weapon: Option<WeaponType>,
        hits: u32,
    },
    /// 받은 공격이 빗나간 횟수 (민첩 수련).
    Evades { count: u32 },
    /// MP 를 쓴 스킬 사용 횟수 (지능 수련).
    MpSkills { count: u32 },
    /// 허수아비 타격 한 번 (훈련장). 근접은 힘, 지팡이는 지능.
    DummyStrike { weapon: Option<WeaponType> },
}

/// 활동을 단련 카운터와 수련 막대에 반영하고 단계·스탯이 오른 이벤트(서술, 본문)를 돌려준다. 상태 버전은 올리지 않는다.
pub(super) fn apply(state: &mut WorldState, activity: Activity) -> Vec<(String, EventBody)> {
    let mut events = Vec::new();
    // 접속이 끊긴 채 끝난 전투(자동 조종)의 활동은 수련·단련에 넣지 않는다.
    if !matches!(
        activity,
        Activity::Walked { .. } | Activity::DummyStrike { .. }
    ) && !state.signal.connected()
    {
        return events;
    }
    match activity {
        Activity::Walked {
            at,
            walk_seconds,
            run_seconds,
        } => {
            let day = at.0 / SECONDS_PER_DAY;
            let (walk_seconds, run_seconds) = connected_part(state, at, walk_seconds, run_seconds);
            let (up, counted) =
                passive::record_walk(&mut state.character, at, walk_seconds, run_seconds);
            events.extend(passive_up(up));
            // 같은 이동 시간이 체력(걷기·달리기, 일 상한은 걷기 단련과 같다)과 민첩(달리기만) 막대를 각각 채운다.
            events.extend(train(state, day, TrainingSource::MovingSecond, counted));
            let weighted = walk_seconds.saturating_add(run_seconds * 3 / 2);
            if let Some(run_counted) = run_seconds.saturating_mul(counted).checked_div(weighted) {
                events.extend(train(
                    state,
                    day,
                    TrainingSource::RunningSecond,
                    run_counted,
                ));
            }
        }
        Activity::HitsTaken { hits } => {
            events.extend(passive_up(passive::record_hits_taken(
                &mut state.character,
                hits,
            )));
            let counted = hits.min(battle_cap(state, TrainingSource::HitTaken));
            let day = today(state);
            events.extend(train(
                state,
                day,
                TrainingSource::HitTaken,
                u64::from(counted),
            ));
        }
        Activity::WeaponHits { weapon, hits } => {
            if hits > 0
                && let Some(level) = passive::record_weapon_hits(&mut state.character, weapon, hits)
            {
                events.push((
                    skill_text::weapon_up(weapon, level),
                    EventBody::WeaponProficiencyUp {
                        weapon_type: weapon.into(),
                        level,
                    },
                ));
            }
        }
        Activity::BasicHits { weapon, hits } => {
            // 실전 근접(검·단검·맨손) 적중만 힘 막대를 채운다. 지팡이·활은 근접이 아니다.
            if matches!(
                weapon,
                None | Some(WeaponType::Sword) | Some(WeaponType::Dagger)
            ) {
                let day = today(state);
                events.extend(train(state, day, TrainingSource::MeleeHit, u64::from(hits)));
            }
        }
        Activity::Evades { count } => {
            let day = today(state);
            let counted = count.min(battle_cap(state, TrainingSource::Evade));
            events.extend(train(state, day, TrainingSource::Evade, u64::from(counted)));
        }
        Activity::MpSkills { count } => {
            let day = today(state);
            let counted = count.min(battle_cap(state, TrainingSource::MpSkill));
            events.extend(train(
                state,
                day,
                TrainingSource::MpSkill,
                u64::from(counted),
            ));
        }
        Activity::DummyStrike { weapon } => {
            let source = if weapon == Some(WeaponType::Staff) {
                TrainingSource::StaffDummy
            } else {
                TrainingSource::DummyMelee
            };
            let day = today(state);
            events.extend(train(state, day, source, 1));
            if source == TrainingSource::DummyMelee {
                hidden_strike(state, day);
            }
            events.extend(affinity::strike(state, day));
            if !state.catching_up && state.signal.connected() {
                quest::dummy_hit(state);
            }
        }
    }
    events
}

/// 이동이 끝난 순간 걸은 시간을 반영한다 (`stamina::settle` 이 부른다). 변화가 있으면 `state_version` 을 올리고 이벤트를 남긴다.
pub(super) fn walked(state: &mut WorldState, at: GameTime, walk_seconds: u64, run_seconds: u64) {
    let events = apply(
        state,
        Activity::Walked {
            at,
            walk_seconds,
            run_seconds,
        },
    );
    if events.is_empty() {
        return;
    }
    state.state_version = StateVersion(state.state_version.0 + 1);
    for (text, body) in events {
        state.append_event(text, body);
    }
}

/// 이동 시간 중 접속 구간과 겹친 몫만 남긴다 (이동이 시작해 끝난 구간 전체 대비 비율).
fn connected_part(state: &WorldState, at: GameTime, walk: u64, run: u64) -> (u64, u64) {
    let Some(travel) = &state.travel else {
        return (walk, run);
    };
    let total = at.0.saturating_sub(travel.departed_at.0);
    let connected = state
        .signal
        .connected_seconds(travel.departed_at, at)
        .min(total);
    let scale = |seconds: u64| {
        seconds
            .saturating_mul(connected)
            .checked_div(total)
            .unwrap_or(0)
    };
    (scale(walk), scale(run))
}

/// 근접 허수아비 타격을 숨은 점수에 센다 (design/35 §2): 접속 중이고 단계 장소에서 레벨이 구간 안일 때(창이 열렸을 때)만이다.
/// 점수는 보이는 수련과 별개의 풀이라 보이는 수련의 상한·일 +1 을 쓰지 않는다. 이벤트는 없고 스냅샷의 거친 단계만 움직인다.
fn hidden_strike(state: &mut WorldState, day: u64) {
    if state.catching_up || !state.signal.connected() {
        return;
    }
    let Some(stage) = open_stage(
        &state.catalog.training_stages,
        stage::location(state),
        state.character.level,
    )
    .cloned() else {
        return;
    };
    credit_hidden(&mut state.character, &stage, day);
}

/// 활동표의 전투당 반영 상한 (행이 없거나 상한이 없으면 제한 없음).
fn battle_cap(state: &WorldState, source: TrainingSource) -> u32 {
    training_def(&state.catalog.training, source)
        .and_then(|def| def.battle_cap)
        .unwrap_or(u32::MAX)
}

/// 지금의 게임 날짜 (전투 정산처럼 시계를 받지 못하는 길은 전투 종료가 채운 `activity_time` 을 쓴다).
fn today(state: &WorldState) -> u64 {
    state.activity_time.0 / SECONDS_PER_DAY
}

/// 수련 막대를 올리고 +1 이 났으면 `stat_trained` 를 돌려준다 (능력치 전후 값 포함).
fn train(
    state: &mut WorldState,
    day: u64,
    source: TrainingSource,
    amount: u64,
) -> Option<(String, EventBody)> {
    if state.catching_up {
        return None;
    }
    let def = training_def(&state.catalog.training, source)?.clone();
    let before = attributes(state);
    let Trained { stat, .. } = training::credit(&mut state.character, day, &def, amount)?;
    let after = attributes(state);
    let changes = before
        .iter()
        .zip(&after)
        .filter(|(b, a)| b.value != a.value)
        .map(|(b, a)| AttributeChange {
            id: b.id,
            before: b.value,
            after: a.value,
        })
        .collect();
    Some((
        format!(
            "{}이(가) 수련으로 +1 올랐다. 되돌릴 수 없다.",
            stats::stat_label(stat)
        ),
        EventBody::StatTrained {
            stat,
            total: state.character.stat_totals(state.character.level).get(stat),
            changes,
        },
    ))
}

fn attributes(state: &WorldState) -> Vec<AttributeEntry> {
    let weapon = state.character.weapon_type(&state.catalog.items);
    attribute_entries(
        &state.character,
        &state.catalog.items,
        proficiency_bonus(&state.character, weapon),
    )
}

fn passive_up(up: Option<PassiveUp>) -> Vec<(String, EventBody)> {
    up.map(|up| {
        (
            skill_text::passive_up(up.id, up.level),
            EventBody::PassiveLevelUp {
                passive: up.id.to_owned(),
                level: up.level,
            },
        )
    })
    .into_iter()
    .collect()
}

/// 허수아비 타격 한 번과 같은 모양의 공개 진입점: 호출자(`dummy`)가 이벤트를 `emit` 한다.
pub(super) fn dummy_strike(
    state: &mut WorldState,
    now: GameTime,
    weapon: Option<WeaponType>,
) -> Vec<(String, EventBody)> {
    state.activity_time = now;
    apply(state, Activity::DummyStrike { weapon })
}
