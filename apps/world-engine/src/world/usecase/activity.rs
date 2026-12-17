//! 활동 이벤트 처리 한 곳 (design/33): 서버가 확정한 활동(이동 시간·적중·피격)을 받아 단련 카운터를 올리고
//! 단계가 오른 것을 이벤트로 돌려준다. 클라이언트·AI 는 카운터를 바꾸지 못한다. 수련(스탯 +1, #364)도 이 한 곳에서
//! 같은 활동으로 각각의 카운터를 올린다.

use living_world_domain::item::WeaponType;
use living_world_domain::time::GameTime;
use living_world_protocol::{EventBody, StateVersion};
use living_world_rules::passive::{self, PassiveUp};

use super::skill_text;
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
    /// 장착한 무기 계열로 적중한 횟수 (공격·스킬 적중 합).
    WeaponHits { weapon: WeaponType, hits: u32 },
}

/// 활동을 단련 카운터에 반영하고 단계가 오른 이벤트(서술, 본문)를 돌려준다. 상태 버전은 올리지 않는다.
pub(super) fn apply(state: &mut WorldState, activity: Activity) -> Vec<(String, EventBody)> {
    let character = &mut state.character;
    match activity {
        Activity::Walked {
            at,
            walk_seconds,
            run_seconds,
        } => passive_up(passive::record_walk(
            character,
            at,
            walk_seconds,
            run_seconds,
        )),
        Activity::HitsTaken { hits } => passive_up(passive::record_hits_taken(character, hits)),
        Activity::WeaponHits { weapon, hits } => {
            if hits == 0 {
                return Vec::new();
            }
            passive::record_weapon_hits(character, weapon, hits)
                .map(|level| {
                    (
                        skill_text::weapon_up(weapon, level),
                        EventBody::WeaponProficiencyUp {
                            weapon_type: weapon.into(),
                            level,
                        },
                    )
                })
                .into_iter()
                .collect()
        }
    }
}

/// 이동이 끝난 순간 걸은 시간을 반영한다 (`stamina::settle` 이 부른다). 단계가 올랐으면 `state_version` 을 올리고 이벤트를 남긴다.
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
