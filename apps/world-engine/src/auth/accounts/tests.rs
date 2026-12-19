use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::http::{HeaderMap, HeaderValue, header};
use living_world_domain::time::GameTime;
use living_world_storage::MemoryStorage;

use super::*;
use crate::clock::ClockReading;
use crate::world::{Caller, SessionResolver};

const T0: u64 = 1_700_000_000_000;
const HOUR: u64 = 60 * 60 * 1_000;
const DAY: u64 = 24 * HOUR;

/// 손으로 옮기는 서버 시각.
#[derive(Debug)]
struct StepClock(AtomicU64);

impl StepClock {
    fn advance(&self, ms: u64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Clock for StepClock {
    fn now(&self) -> ClockReading {
        ClockReading {
            game_time: GameTime(0),
            time_scale: 1.0,
            server_time_ms: self.0.load(Ordering::SeqCst),
        }
    }
}

struct Fixture {
    accounts: Accounts,
    store: Arc<MemoryStorage>,
    clock: Arc<StepClock>,
}

fn fixture() -> Fixture {
    let store = Arc::new(MemoryStorage::new());
    let clock = Arc::new(StepClock(AtomicU64::new(T0)));
    let accounts = Accounts::new(
        Arc::clone(&store) as Arc<dyn AccountStore>,
        Arc::clone(&clock) as Arc<dyn Clock>,
        ClientIpSource::Peer,
    );
    Fixture {
        accounts,
        store,
        clock,
    }
}

fn ip(last: u8) -> ClientIp {
    ClientIp(IpAddr::from([192, 0, 2, last]))
}

fn code_of(error: WorldError) -> ErrorCode {
    match error {
        WorldError::Rejected(api) => api.code,
        other => panic!("거절이 아니다: {other:?}"),
    }
}

fn bearer_headers(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
    );
    headers
}

#[tokio::test]
async fn a_guest_account_gets_a_working_session_and_a_recovery_code() {
    let f = fixture();
    let guest = f.accounts.create_guest(ip(1)).await.unwrap();
    assert!(guest.account_id.0.starts_with("acc_"));
    assert_eq!(guest.expires_at_ms, T0 + 30 * DAY);
    assert!(!guest.recovery_code.expose().is_empty());
    let account = f
        .accounts
        .authenticate(guest.session_token.expose())
        .await
        .unwrap();
    assert_eq!(account, guest.account_id);
    let other = f.accounts.create_guest(ip(1)).await.unwrap();
    assert_ne!(other.account_id, guest.account_id);
}

#[tokio::test]
async fn unknown_and_expired_tokens_are_unauthenticated() {
    let f = fixture();
    let guest = f.accounts.create_guest(ip(1)).await.unwrap();
    let error = f.accounts.authenticate("nope").await.unwrap_err();
    assert_eq!(code_of(error), ErrorCode::Unauthenticated);
    f.clock.advance(30 * DAY);
    let error = f
        .accounts
        .authenticate(guest.session_token.expose())
        .await
        .unwrap_err();
    assert_eq!(code_of(error), ErrorCode::Unauthenticated);
}

#[tokio::test]
async fn using_a_session_slides_its_expiry_at_most_hourly() {
    let f = fixture();
    let guest = f.accounts.create_guest(ip(1)).await.unwrap();
    let token = guest.session_token.expose();
    let stored = |f: &Fixture| {
        let store = Arc::clone(&f.store);
        let hash = hash_token(token);
        let now = f.clock.now().server_time_ms;
        async move { store.session(&hash, now).await.unwrap().unwrap() }
    };

    f.clock.advance(HOUR / 2);
    f.accounts.authenticate(token).await.unwrap();
    assert_eq!(
        stored(&f).await.expires_at_ms,
        T0 + 30 * DAY,
        "한 시간 안에는 쓰지 않는다"
    );

    f.clock.advance(20 * DAY);
    f.accounts.authenticate(token).await.unwrap();
    let slid = stored(&f).await;
    assert_eq!(slid.last_used_ms, T0 + HOUR / 2 + 20 * DAY);
    assert_eq!(slid.expires_at_ms, slid.last_used_ms + 30 * DAY);

    // 첫 만료(30일)를 지나도 쓰는 동안은 산다.
    f.clock.advance(15 * DAY);
    f.accounts.authenticate(token).await.unwrap();
}

#[tokio::test]
async fn recovery_opens_a_new_session_on_the_same_account() {
    let f = fixture();
    let guest = f.accounts.create_guest(ip(1)).await.unwrap();
    let grant = f
        .accounts
        .recover(ip(2), &guest.recovery_code)
        .await
        .unwrap();
    assert_eq!(grant.account_id, guest.account_id);
    assert_ne!(grant.session_token, guest.session_token);
    for token in [&grant.session_token, &guest.session_token] {
        assert_eq!(
            f.accounts.authenticate(token.expose()).await.unwrap(),
            guest.account_id
        );
    }
    // 코드는 계속 유효하다 (기기를 또 잃을 수 있다).
    f.accounts
        .recover(ip(2), &guest.recovery_code)
        .await
        .unwrap();
}

#[tokio::test]
async fn wrong_recovery_codes_are_all_the_same_rejection() {
    let f = fixture();
    let guest = f.accounts.create_guest(ip(1)).await.unwrap();
    let mut flipped = guest.recovery_code.expose().to_owned();
    let last = flipped.pop().unwrap();
    flipped.push(if last == '2' { '3' } else { '2' });
    // 앞 열쇠는 맞고 비밀만 틀림 / 열쇠 자체가 없음 / 모양이 틀림.
    let nowhere = "0".repeat(30);
    for attempt in [flipped.as_str(), nowhere.as_str(), "garbage"] {
        let error = f
            .accounts
            .recover(ip(3), &Secret::new(attempt.to_owned()))
            .await
            .unwrap_err();
        assert_eq!(code_of(error), ErrorCode::Unauthenticated, "{attempt}");
    }
}

#[tokio::test]
async fn guest_creation_is_rate_limited_per_address() {
    let f = fixture();
    for _ in 0..GUEST_LIMIT.max {
        f.accounts.create_guest(ip(1)).await.unwrap();
    }
    let error = f.accounts.create_guest(ip(1)).await.unwrap_err();
    assert_eq!(code_of(error), ErrorCode::RateLimited);
    f.accounts.create_guest(ip(2)).await.unwrap();
    f.clock.advance(HOUR);
    f.accounts.create_guest(ip(1)).await.unwrap();
}

#[tokio::test]
async fn recovery_attempts_are_rate_limited_even_when_correct() {
    let f = fixture();
    let guest = f.accounts.create_guest(ip(1)).await.unwrap();
    for _ in 0..RECOVER_LIMIT.max {
        let _ = f.accounts.recover(ip(9), &Secret::new("x".into())).await;
    }
    let error = f
        .accounts
        .recover(ip(9), &guest.recovery_code)
        .await
        .unwrap_err();
    assert_eq!(code_of(error), ErrorCode::RateLimited);
    f.accounts
        .recover(ip(8), &guest.recovery_code)
        .await
        .unwrap();
}

#[tokio::test]
async fn sign_out_closes_only_that_session() {
    let f = fixture();
    let guest = f.accounts.create_guest(ip(1)).await.unwrap();
    let grant = f
        .accounts
        .recover(ip(1), &guest.recovery_code)
        .await
        .unwrap();
    f.accounts
        .sign_out(guest.session_token.expose())
        .await
        .unwrap();
    assert!(
        f.accounts
            .authenticate(guest.session_token.expose())
            .await
            .is_err()
    );
    assert!(
        f.accounts
            .authenticate(grant.session_token.expose())
            .await
            .is_ok()
    );
    let again = f
        .accounts
        .sign_out(guest.session_token.expose())
        .await
        .unwrap_err();
    assert_eq!(code_of(again), ErrorCode::Unauthenticated);
}

#[tokio::test]
async fn the_resolver_keeps_legacy_callers_and_rejects_bad_tokens() {
    let f = fixture();
    let guest = f.accounts.create_guest(ip(1)).await.unwrap();

    let legacy = f.accounts.resolve(&HeaderMap::new()).await.unwrap();
    assert_eq!(legacy, Caller::Legacy);

    let headers = bearer_headers(guest.session_token.expose());
    let caller = f.accounts.resolve(&headers).await.unwrap();
    assert_eq!(caller, Caller::Account(guest.account_id.clone()));

    let mut subprotocol = HeaderMap::new();
    subprotocol.insert(
        header::SEC_WEBSOCKET_PROTOCOL,
        HeaderValue::from_str(&format!("v1, bearer.{}", guest.session_token.expose())).unwrap(),
    );
    let caller = f.accounts.resolve(&subprotocol).await.unwrap();
    assert_eq!(caller, Caller::Account(guest.account_id));

    let error = f
        .accounts
        .resolve(&bearer_headers("expired-or-wrong"))
        .await
        .unwrap_err();
    assert_eq!(code_of(error), ErrorCode::Unauthenticated);
}
