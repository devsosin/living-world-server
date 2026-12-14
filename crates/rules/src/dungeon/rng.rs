//! 방별 난수: 월드 시드·런 번호·방 ID·용도에서 파생해 호출 순서에 기대지 않는다.

use living_world_domain::ids::RoomId;

const MIX_RUN: u64 = 0x9E37_79B9_7F4A_7C15;
const MIX_ROOM: u64 = 0xC2B2_AE3D_27D4_EB4F;

/// `[0, 1)` 의 난수. 같은 (시드, 런, 방, 용도) 면 늘 같다.
pub fn room_roll(world_seed: u64, run_id: u64, room: &RoomId, salt: u64) -> f64 {
    let mut state = world_seed
        ^ run_id.wrapping_mul(MIX_RUN)
        ^ room_hash(room).wrapping_mul(MIX_ROOM)
        ^ salt.rotate_left(32);
    state = splitmix(state);
    (splitmix(state) >> 11) as f64 / (1u64 << 53) as f64
}

fn room_hash(room: &RoomId) -> u64 {
    room.0.bytes().fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
    })
}

fn splitmix(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}
