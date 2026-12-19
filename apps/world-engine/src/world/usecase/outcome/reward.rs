//! 승리 보상: 전투 ID 당 한 번 경험치·골드·드롭을 캐릭터에게 준다.
//! 경험치는 두 풀로 나뉜다. 일반 풀(잡몹·부하)은 파티 규모 배수·균등 분할(D-053·D-055), 던전 보스 방 보스의 보스 풀
//! (`boss_exp` + 보스 처치 경험치)은 처치 횟수 배율과 플레이어 50%·포획 몬스터 50% 분할을 쓴다(D-093·D-092, `rules::growth`).

use living_world_domain::ids::ItemId;
use living_world_domain::unit::UnitKind;
use living_world_protocol::{BattleEndInfo, BattleResult, BattleSide, EventBody};
use living_world_rules::battle::BattleOutcome;
use living_world_rules::growth::{boss_share, monster_xp_share, party_xp_share};

use super::super::dungeon::{self, BossRoom};
use super::super::loot;
use super::super::stage;
use crate::battle::BattleReport;
use crate::world::types::WorldState;

/// 승리 경험치 정산: 플레이어가 받는 총량과 포획 몬스터 한 마리의 몫.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::world::usecase) struct Share {
    /// 플레이어 몫 (일반 풀 몫 + 보스 풀 몫).
    pub player: u64,
    /// 출전한 포획 몬스터 한 마리의 몫 (일반 풀 몫 + 보스 풀 몫).
    pub monster: u64,
    /// 보스 방 승리면 보스 풀 정산.
    pub boss: Option<BossShareLine>,
}

/// 종료 문장에 따로 보이는 보스 몫.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::world::usecase) struct BossShareLine {
    /// 플레이어가 받는 보스 풀 몫.
    pub player: u64,
    /// 이 승리 전의 처치 횟수 (0 이면 첫 처치).
    pub kills_before: u32,
}

/// 장부에 없는 전투의 보상만 지급하고 정산을 돌려준다(이미 지급했으면 `None`). 같은 전투를 다시 반영해도 두 번 주지 않는다.
/// 보스 방 승리면 보스 처치 횟수도 한 번 올린다(도주·패배는 세지 않는다). 골드·드롭은 쓰러뜨린 적 전부의 합이다.
/// 드롭은 한 번의 상태 변경(같은 `state_version`)으로 가방·보류에 나뉘어 들어간다.
pub(super) fn claim(
    state: &mut WorldState,
    report: &BattleReport,
    outcome: &BattleOutcome,
) -> Option<Share> {
    let reward = state.rewards.claim(report.state.battle_id, outcome)?;
    let share = settle(
        state,
        &report.end,
        u64::from(reward.experience),
        u64::from(reward.boss_experience),
    );
    let level_before = state.character.level;
    let gain = state.character.gain_exp(share.player);
    if gain.points_gained > 0 {
        let (points, unspent_points) = (gain.points_gained, state.character.unspent_points);
        state.append_event(
            format!("레벨이 올랐다. 스탯 포인트 {points}개를 얻었다."),
            EventBody::StatPointsGained {
                points,
                unspent_points,
            },
        );
    }
    stage::level_changed(state, level_before);
    if let Some(room) = dungeon::boss_room(state) {
        state.character.record_boss_kill(&room.dungeon);
    }
    state.character.gold = state.character.gold.saturating_add(reward.gold);
    loot::settle_battle_drops(state, &stacks(reward.drops));
    Some(share)
}

/// 승리 전투에서 받게 될 경험치 정산 (전투 종료 문장용, 보스 처치 횟수는 올리기 전 값). 승리가 아니면 `None`.
pub(in crate::world::usecase) fn player_share(
    state: &WorldState,
    end: &BattleEndInfo,
) -> Option<Share> {
    let BattleResult::Victory {
        experience,
        boss_experience,
        ..
    } = &end.result
    else {
        return None;
    };
    Some(settle(
        state,
        end,
        u64::from(*experience),
        u64::from(*boss_experience),
    ))
}

/// 두 풀을 나눠 정산한다. `total` 은 쓰러뜨린 적 경험치 합, `boss_kill` 은 그중 보스 몫.
fn settle(state: &WorldState, end: &BattleEndInfo, total: u64, boss_kill: u64) -> Share {
    let tamed = tamed_sharers(state, end);
    // 공동 전투는 멤버 모두와 그 포획 몬스터를 센 인원으로 나눈다 (참가 못 한 멤버의 몫은 사라진다, D-189).
    let sharers = end
        .party
        .as_ref()
        .filter(|party| party.sharers > 0)
        .map_or(1 + tamed, |party| u64::from(party.sharers));
    let normal = party_xp_share(total.saturating_sub(boss_kill), sharers);
    let mut share = Share {
        player: normal,
        monster: monster_xp_share(normal),
        boss: None,
    };
    if let Some(BossRoom { dungeon, exp }) = dungeon::boss_room(state) {
        let kills_before = state.character.boss_kills_of(&dungeon);
        let pool = boss_share(exp + boss_kill, kills_before, tamed);
        share.player += pool.player;
        share.monster += pool.each_monster;
        share.boss = Some(BossShareLine {
            player: pool.player,
            kills_before,
        });
    }
    share
}

/// 경험치를 나눠 받는 출전한 포획 몬스터 수: 이탈하지 않은 포획 몬스터 아군 (쓰러진 몫은 남은 이에게 가지 않는다).
pub(in crate::world::usecase) fn tamed_sharers(state: &WorldState, end: &BattleEndInfo) -> u64 {
    end.unit_records
        .iter()
        .filter(|record| record.side == BattleSide::Allied && !record.withdrawn)
        .filter(|record| {
            state
                .army
                .get(record.id)
                .is_some_and(|unit| matches!(unit.kind, UnitKind::CapturedMonster { .. }))
        })
        .count() as u64
}

/// 같은 아이템을 합친다 (처음 나온 순서 유지).
fn stacks(drops: Vec<ItemId>) -> Vec<(ItemId, u32)> {
    let mut stacks: Vec<(ItemId, u32)> = Vec::new();
    for item in drops {
        match stacks.iter_mut().find(|(known, _)| *known == item) {
            Some((_, count)) => *count += 1,
            None => stacks.push((item, 1)),
        }
    }
    stacks
}
