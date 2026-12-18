//! 파티 규칙 수치 (D-186, 모두 가설: 측정 뒤 조정). 시간은 실시간 밀리초다.

/// 정원: 한 파티에 최대 4인 (파티장 포함).
pub const CAPACITY: usize = 4;

/// 파티가 되는 최소 인원 (혼자는 파티가 아니다).
pub const MIN_GROUP: usize = 2;

/// 초대가 만료되기까지: 60초.
pub const INVITE_TTL_MS: u64 = 60_000;

/// 파티장이 끊긴 채 이만큼 지나면 다음 접속 중 멤버에게 자동 위임한다: 120초 (D-144 접속 표식과 같다).
pub const LEADER_GRACE_MS: u64 = 120_000;

/// 멤버가 이만큼 끊겨 있으면 자동 탈퇴한다: 30분.
pub const AUTO_LEAVE_MS: u64 = 30 * 60 * 1000;

/// 공동 이동 준비 확인이 끝나기까지: 30초 (D-187).
pub const READY_CHECK_MS: u64 = 30_000;
