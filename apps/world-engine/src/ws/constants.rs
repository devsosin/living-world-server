//! WebSocket 구독 고정 값.

use std::time::Duration;

/// 연결당 보내기 대기열 크기. 재전송 상한(500)과 시작 스냅샷이 들어가고도 남아야 한다.
pub const OUTBOUND_CAPACITY: usize = 1_024;

/// 쿼리에 `resume_from` 이 없을 때 첫 메시지(`resume`)를 기다리는 시간. 지나면 새 연결로 본다.
pub const RESUME_WAIT: Duration = Duration::from_millis(500);

/// 서버가 ping 을 보내는 간격.
pub const PING_INTERVAL: Duration = Duration::from_secs(20);

/// 클라이언트에서 아무 프레임도 오지 않아도 기다리는 시간 (ping 간격 + 이 시간이 지나면 끊는다).
pub const PONG_TIMEOUT: Duration = Duration::from_secs(10);

/// 프레임 하나를 소켓에 쓰는 데 허용하는 시간 (넘으면 느린 구독자로 보고 끊는다).
pub const SEND_TIMEOUT: Duration = Duration::from_secs(5);

/// 종료 때 close 프레임과 쓰기 태스크 정리를 기다리는 시간.
pub const CLOSE_GRACE: Duration = Duration::from_secs(2);

/// close 코드: 서버 종료 (Going Away).
pub const CLOSE_GOING_AWAY: u16 = 1001;

/// close 코드: 정책 위반 — 느린 구독자·응답 없음. 클라이언트는 `resume_from` 으로 다시 붙는다.
pub const CLOSE_POLICY: u16 = 1008;

/// close 코드: 같은 캐릭터의 새 연결에 밀려났다 (D-183, 앱 정의 범위). 클라이언트는 이 코드로 닫히면 자동으로 다시 붙지 않는다.
pub const CLOSE_REPLACED: u16 = 4001;
