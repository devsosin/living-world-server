//! 런 상태기계: 입장 → 방 선택·해결(앞으로만) → 보스 클리어/포기/패배.

use living_world_domain::character::{Character, DungeonCooldown, DungeonRun, RunStatus};
use living_world_domain::ids::RoomId;
use living_world_domain::time::GameTime;
use living_world_domain::world::{Dungeon, RoomKind};

use super::constants::{REST_ROOM_PERCENT, SCOUTING_PREVIEW_MASTERY};

/// 던전 행동을 할 수 없는 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DungeonError {
    #[error("던전 입구에 있지 않다")]
    NotAtEntrance,
    #[error("이 던전은 쿨다운 중이다")]
    Cooldown { until: GameTime },
    #[error("이미 던전에 들어가 있다")]
    AlreadyInDungeon,
    #[error("던전 안에 있지 않다")]
    NotInDungeon,
    #[error("고를 수 없는 방이다")]
    RoomNotAvailable,
    #[error("지금 방을 아직 해결하지 않았다")]
    RoomNotResolved,
    #[error("이 방에서는 쉴 수 없다")]
    RestUnavailable,
}

/// 방 해결의 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomOutcome {
    /// 보스 방을 해결해 던전을 클리어했다.
    pub cleared: bool,
}

/// 다음 방 후보와 (정찰 숙련 5 이상이면) 보이는 종류.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub room: RoomId,
    pub kind: Option<RoomKind>,
}

/// 던전에 들어간다 (이동·전투 중이 아님은 호출하는 쪽이 본다). 입구 방에서 시작하고 해결 전 상태다.
///
/// # Errors
/// 입구가 아님·쿨다운·이미 던전 중.
pub fn enter(
    character: &mut Character,
    dungeon: &Dungeon,
    run_id: u64,
    at_entrance: bool,
    now: GameTime,
) -> Result<(), DungeonError> {
    if character
        .dungeon_run
        .as_ref()
        .is_some_and(|run| run.status == RunStatus::Active)
    {
        return Err(DungeonError::AlreadyInDungeon);
    }
    if !at_entrance {
        return Err(DungeonError::NotAtEntrance);
    }
    if let Some(cooldown) = character
        .dungeon_cooldowns
        .iter()
        .find(|c| c.dungeon == dungeon.id && now < c.until)
    {
        return Err(DungeonError::Cooldown {
            until: cooldown.until,
        });
    }
    character.dungeon_run = Some(DungeonRun {
        dungeon: dungeon.id.clone(),
        run_id,
        current_room: dungeon.entrance_room().id.clone(),
        room_resolved: false,
        cleared_rooms: Vec::new(),
        rest_used: false,
        exp_gained: 0,
        gold_gained: 0,
        items_gained: Vec::new(),
        mastery_at_entry: Vec::new(),
        retry_after: None,
        status: RunStatus::Active,
    });
    Ok(())
}

/// 지금 방에서 갈 수 있는 다음 방 (해결 전이면 비어 있다). 종류는 정찰 숙련이 높아야 보인다.
pub fn previews(dungeon: &Dungeon, run: &DungeonRun, scouting: Option<u32>) -> Vec<Preview> {
    if !run.room_resolved {
        return Vec::new();
    }
    let visible = scouting.is_some_and(|level| level >= SCOUTING_PREVIEW_MASTERY);
    dungeon
        .next_rooms(&run.current_room)
        .into_iter()
        .map(|room| Preview {
            room: room.id.clone(),
            kind: visible.then_some(room.kind),
        })
        .collect()
}

/// 다음 방을 고른다: 지금 방을 해결했고 그 방에서 이어진 방이어야 한다 (되돌아갈 수 없다).
///
/// # Errors
/// 던전 중이 아님·미해결·이어지지 않은 방.
pub fn choose_room(
    character: &mut Character,
    dungeon: &Dungeon,
    room: &RoomId,
) -> Result<(), DungeonError> {
    let run = active_run(character, dungeon)?;
    if !run.room_resolved {
        return Err(DungeonError::RoomNotResolved);
    }
    if !dungeon
        .next_rooms(&run.current_room)
        .iter()
        .any(|r| &r.id == room)
    {
        return Err(DungeonError::RoomNotAvailable);
    }
    run.current_room = room.clone();
    run.room_resolved = false;
    Ok(())
}

/// 지금 방을 해결한 것으로 기록한다 (전투 승리·보물 정산·함정 처리). 보스 방이면 던전을 클리어한다
/// (런 종료는 `end_run` 이 한다).
///
/// # Errors
/// 던전 중이 아니거나 이미 해결한 방.
pub fn resolve_room(
    character: &mut Character,
    dungeon: &Dungeon,
) -> Result<RoomOutcome, DungeonError> {
    let run = active_run(character, dungeon)?;
    if run.room_resolved {
        return Err(DungeonError::RoomNotAvailable);
    }
    run.room_resolved = true;
    run.cleared_rooms.push(run.current_room.clone());
    Ok(RoomOutcome {
        cleared: run.current_room == dungeon.boss_room,
    })
}

/// 휴식 방에서 쉰다: 런당 1회, HP·MP 를 최대치(`max_hp`·`max_mp`, 장비 반영)의 50% 만큼 회복하고 방을 해결한 것으로 본다. 회복량을 돌려준다.
///
/// # Errors
/// 휴식 방이 아님·이미 썼음·이미 해결.
pub fn use_rest(
    character: &mut Character,
    dungeon: &Dungeon,
    max_hp: u32,
    max_mp: u32,
) -> Result<(u32, u32), DungeonError> {
    let (hp, mp) = (character.hp, character.mp);
    let run = active_run(character, dungeon)?;
    let is_rest = dungeon
        .room(&run.current_room)
        .is_some_and(|room| room.kind == RoomKind::Rest);
    if !is_rest || run.rest_used || run.room_resolved {
        return Err(DungeonError::RestUnavailable);
    }
    run.rest_used = true;
    run.room_resolved = true;
    run.cleared_rooms.push(run.current_room.clone());
    let heal = |max: u32, now: u32| (max * REST_ROOM_PERCENT / 100).min(max - now);
    let (gain_hp, gain_mp) = (heal(max_hp, hp), heal(max_mp, mp));
    character.hp += gain_hp;
    character.mp += gain_mp;
    Ok((gain_hp, gain_mp))
}

/// 런을 끝낸다: `Cleared` 면 쿨다운을 시작하고, 어떤 끝이든 런을 비우고 끝난 런을 돌려준다.
///
/// # Errors
/// 던전 중이 아님.
pub fn end_run(
    character: &mut Character,
    dungeon: &Dungeon,
    status: RunStatus,
    now: GameTime,
) -> Result<DungeonRun, DungeonError> {
    active_run(character, dungeon)?;
    let mut run = character
        .dungeon_run
        .take()
        .ok_or(DungeonError::NotInDungeon)?;
    run.status = status;
    if status == RunStatus::Cleared {
        let until = GameTime(now.0 + dungeon.cooldown_game_seconds);
        character
            .dungeon_cooldowns
            .retain(|c| c.dungeon != dungeon.id);
        character.dungeon_cooldowns.push(DungeonCooldown {
            dungeon: dungeon.id.clone(),
            until,
        });
    }
    Ok(run)
}

/// 던전을 포기한다 (`abandoned`, 쿨다운 없음, 진행은 초기화).
///
/// # Errors
/// 던전 중이 아님.
pub fn leave(
    character: &mut Character,
    dungeon: &Dungeon,
    now: GameTime,
) -> Result<DungeonRun, DungeonError> {
    end_run(character, dungeon, RunStatus::Abandoned, now)
}

fn active_run<'a>(
    character: &'a mut Character,
    dungeon: &Dungeon,
) -> Result<&'a mut DungeonRun, DungeonError> {
    character
        .dungeon_run
        .as_mut()
        .filter(|run| run.status == RunStatus::Active && run.dungeon == dungeon.id)
        .ok_or(DungeonError::NotInDungeon)
}
