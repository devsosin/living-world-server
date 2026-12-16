//! 던전 규칙 (design/22, D-030): 입장 조건, 방 선택·해결, 휴식, 함정 판정, 런 종료와 쿨다운, 보물 굴림.
//! 순수 계산이다 — 난수는 월드 시드·런 번호·방에서 파생해 같은 입력이면 같은 결과다.

mod constants;
mod loot;
mod rng;
mod run;
mod trap;

pub use constants::{
    ENTRANCE_RANGE_KM, FLEE_SAFE_MINUTES, REST_ROOM_PERCENT, SCOUTING_PREVIEW_MASTERY,
    TRAP_BASE_CHANCE, TRAP_CHANCE_MAX, TRAP_CHANCE_MIN, TRAP_DAMAGE_PERCENT,
};
pub use loot::roll_loot;
pub use rng::room_roll;
pub use run::{
    DungeonError, Preview, RoomOutcome, choose_room, end_run, enter, leave, previews, resolve_room,
    use_rest,
};
pub use trap::{TrapChoice, TrapOutcome, resolve_trap, trap_success_chance};

#[cfg(test)]
mod tests;
