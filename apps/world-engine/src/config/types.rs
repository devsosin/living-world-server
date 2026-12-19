//! 설정 타입과 환경변수 읽기.

use std::env;
use std::net::SocketAddr;

use living_world_ai_client::{AiConfig, AiConfigError, ai_chief_factions};
use thiserror::Error;

use crate::auth::ClientIpSource;
use crate::clock::DEFAULT_TIME_SCALE;
use crate::world::SignupPolicy;

/// 바인드 주소 환경변수 키 (예: `127.0.0.1:8080`).
pub const BIND_ADDR_KEY: &str = "WORLD_ENGINE_ADDR";

/// 시간 배율 환경변수 키 (선택). 실제 1초당 게임 초이며 기본은 6 (실제 10초 = 게임 1분).
pub const TIME_SCALE_KEY: &str = "WORLD_ENGINE_TIME_SCALE";

/// 난수 시드 환경변수 키 (선택, 개발용). 정수 하나. 정하면 조우 판정·전투 시드가 모두 같은 수열을 따른다.
pub const SEED_KEY: &str = "WORLD_ENGINE_SEED";

/// DB 접속 URL 환경변수 키 (선택). 있으면 PostgreSQL 에 영속하고 재시작 때 복원한다. 없으면 메모리 모드(재시작하면 새 월드).
pub const DATABASE_URL_KEY: &str = "DATABASE_URL";

/// 빌드한 소스 커밋 환경변수 키 (선택). `catalog.meta`·`catalog.changes` 의 `source_commit` 에 기록한다. 없으면 null.
pub const SOURCE_COMMIT_KEY: &str = "WORLD_ENGINE_SOURCE_COMMIT";

/// 관리자 토큰 환경변수 키 (선택). 있으면 관리자 읽기 경로에 `Authorization: Bearer <토큰>` 이 필요하고, 없으면 루프백(127.0.0.1/::1) 접속만 허용한다.
pub const ADMIN_TOKEN_KEY: &str = "WORLD_ADMIN_TOKEN";

/// 옛 관리자 토큰 키 (폐기 예정). `WORLD_ADMIN_TOKEN` 이 없을 때만 대신 읽고 시작할 때 경고한다.
pub const LEGACY_ADMIN_TOKEN_KEY: &str = "WORLD_ENGINE_ADMIN_TOKEN";

/// 월드 정원 환경변수 키 (선택): 캐릭터 수 상한, 1 이상의 정수. 기본 50 (D-184).
pub const MAX_PLAYERS_KEY: &str = "WORLD_MAX_PLAYERS";

/// 앞단 프록시의 `X-Forwarded-For` 를 요청자 주소로 믿는가 (선택, 기본 꺼짐). nginx 같은 프록시 뒤에서만 켠다: 프록시 없이 켜면 누구나 주소를 꾸며 시도 제한을 피한다.
pub const TRUST_FORWARDED_FOR_KEY: &str = "WORLD_TRUST_FORWARDED_FOR";

/// 가입 스위치 환경변수 키 (선택): `true`/`false`(또는 `1`/`0`, `on`/`off`). 기본 켜짐 (D-184).
pub const SIGNUP_OPEN_KEY: &str = "WORLD_SIGNUP_OPEN";

/// 스케줄러 위치 환경변수 키 (선택): `inprocess`(기본) 또는 `external`(scheduler-worker 가 명령 큐로 깨운다, `DATABASE_URL` 필요).
pub const SCHEDULER_MODE_KEY: &str = "SCHEDULER_MODE";

/// 만기 작업을 누가 깨우는가.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SchedulerMode {
    #[default]
    InProcess,
    External,
}

/// 실행 설정.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub bind_addr: SocketAddr,
    /// 실제 1초당 게임 초.
    pub time_scale: f64,
    /// 고정 시드 (없으면 서버 기본 시드).
    pub seed: Option<u64>,
    /// PostgreSQL 접속 URL (없으면 메모리 모드). 비밀번호가 들어 있을 수 있어 로그에 찍지 않는다.
    pub database_url: Option<String>,
    /// 카탈로그 변경 기록에 남길 커밋 (없으면 null).
    pub source_commit: Option<String>,
    /// 스케줄러 위치 (`SCHEDULER_MODE`).
    pub scheduler: SchedulerMode,
    /// 가입 정원·스위치 (`WORLD_MAX_PLAYERS`·`WORLD_SIGNUP_OPEN`).
    pub signup: SignupPolicy,
    /// 요청자 주소를 읽는 곳 (`WORLD_TRUST_FORWARDED_FOR`).
    pub client_ip: ClientIpSource,
    /// 관리자 읽기 경로 토큰 (비밀: 로그에 찍지 않는다).
    pub admin_token: Option<String>,

    /// AI 모드·예산 (`AI_MODE` 기본 off).
    pub ai: AiConfig,
    /// AI Chief 를 켠 세력 (`AI_CHIEF_FACTIONS`, 기본 없음 = 모두 정책, D-107).
    pub ai_chief: Vec<String>,
}

impl Config {
    /// 프로세스 환경에서 읽는다.
    ///
    /// # Errors
    /// 필수 키가 없거나 값이 올바르지 않으면 `ConfigError`.
    pub fn from_env() -> Result<Config, ConfigError> {
        Config::from_lookup(|key| env::var(key).ok())
    }

    /// 키 조회 함수에서 읽는다 (테스트가 환경을 건드리지 않게).
    ///
    /// # Errors
    /// 필수 키가 없거나 값이 올바르지 않으면 `ConfigError`.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Config, ConfigError> {
        let value = lookup(BIND_ADDR_KEY).ok_or(ConfigError::Missing(BIND_ADDR_KEY))?;
        let bind_addr = value.parse().map_err(|_| ConfigError::Invalid {
            key: BIND_ADDR_KEY,
            value,
        })?;
        let time_scale = match lookup(TIME_SCALE_KEY) {
            None => DEFAULT_TIME_SCALE,
            Some(value) => parse_scale(value)?,
        };
        let seed = lookup(SEED_KEY).map(parse_seed).transpose()?;
        let database_url = lookup(DATABASE_URL_KEY).filter(|url| !url.trim().is_empty());
        let source_commit = lookup(SOURCE_COMMIT_KEY).filter(|commit| !commit.trim().is_empty());
        let scheduler = parse_scheduler(lookup(SCHEDULER_MODE_KEY), database_url.is_some())?;
        Ok(Config {
            bind_addr,
            time_scale,
            seed,
            database_url,
            source_commit,
            scheduler,
            admin_token: admin_token(&lookup),
            signup: parse_signup(&lookup)?,
            client_ip: parse_client_ip(&lookup)?,

            ai: AiConfig::from_lookup(&lookup)?,
            ai_chief: ai_chief_factions(&lookup),
        })
    }
}

/// 관리자 토큰: `WORLD_ADMIN_TOKEN` 우선, 없으면 옛 `WORLD_ENGINE_ADMIN_TOKEN` 으로 대신하고 경고한다 (값은 찍지 않는다).
fn admin_token(lookup: &impl Fn(&str) -> Option<String>) -> Option<String> {
    let present = |key| lookup(key).filter(|token| !token.trim().is_empty());
    let legacy = present(LEGACY_ADMIN_TOKEN_KEY);
    let current = present(ADMIN_TOKEN_KEY);
    if legacy.is_some() {
        tracing::warn!(
            deprecated = LEGACY_ADMIN_TOKEN_KEY,
            replacement = ADMIN_TOKEN_KEY,
            ignored = current.is_some(),
            "폐기 예정 환경변수: 새 이름으로 바꾼다"
        );
    }
    current.or(legacy)
}

fn parse_scale(value: String) -> Result<f64, ConfigError> {
    match value.parse::<f64>() {
        Ok(scale) if scale.is_finite() && scale > 0.0 => Ok(scale),
        _ => Err(ConfigError::Invalid {
            key: TIME_SCALE_KEY,
            value,
        }),
    }
}

/// 정원은 1 이상의 정수, 스위치는 불리언 낱말. 틀린 값은 시작하지 않는다 (조용히 기본값으로 돌리지 않는다).
fn parse_signup(lookup: &impl Fn(&str) -> Option<String>) -> Result<SignupPolicy, ConfigError> {
    let mut policy = SignupPolicy::default();
    if let Some(value) = lookup(MAX_PLAYERS_KEY) {
        policy.max_players = match value.trim().parse::<u32>() {
            Ok(max) if max > 0 => max,
            _ => {
                return Err(ConfigError::Invalid {
                    key: MAX_PLAYERS_KEY,
                    value,
                });
            }
        };
    }
    if let Some(value) = lookup(SIGNUP_OPEN_KEY) {
        policy.open = parse_switch(SIGNUP_OPEN_KEY, value)?;
    }
    Ok(policy)
}

/// 요청자 주소: 기본은 TCP 상대 주소, `WORLD_TRUST_FORWARDED_FOR` 가 켜지면 프록시 헤더.
fn parse_client_ip(
    lookup: &impl Fn(&str) -> Option<String>,
) -> Result<ClientIpSource, ConfigError> {
    let trusted = match lookup(TRUST_FORWARDED_FOR_KEY) {
        None => false,
        Some(value) => parse_switch(TRUST_FORWARDED_FOR_KEY, value)?,
    };
    Ok(if trusted {
        ClientIpSource::ForwardedFor
    } else {
        ClientIpSource::Peer
    })
}

fn parse_seed(value: String) -> Result<u64, ConfigError> {
    value.parse::<u64>().map_err(|_| ConfigError::Invalid {
        key: SEED_KEY,
        value,
    })
}

fn parse_scheduler(
    value: Option<String>,
    has_database: bool,
) -> Result<SchedulerMode, ConfigError> {
    let Some(value) = value.filter(|value| !value.trim().is_empty()) else {
        return Ok(SchedulerMode::InProcess);
    };
    match value.trim().to_ascii_lowercase().as_str() {
        "inprocess" => Ok(SchedulerMode::InProcess),
        // 명령 큐는 프로세스 사이 DB 에 있다: DB 없이는 바깥 스케줄러가 명령을 줄 길이 없다.
        "external" if has_database => Ok(SchedulerMode::External),
        _ => Err(ConfigError::Invalid {
            key: SCHEDULER_MODE_KEY,
            value,
        }),
    }
}

/// 스위치 낱말: `true`/`false`, `1`/`0`, `on`/`off` (대소문자 무시).
fn parse_switch(key: &'static str, value: String) -> Result<bool, ConfigError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "on" => Ok(true),
        "false" | "0" | "off" => Ok(false),
        _ => Err(ConfigError::Invalid { key, value }),
    }
}

/// 설정 오류.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    #[error("필수 환경변수 {0} 가 없다")]
    Missing(&'static str),
    #[error("환경변수 {key} 값이 올바르지 않다: {value}")]
    Invalid { key: &'static str, value: String },
    #[error(transparent)]
    Ai(#[from] AiConfigError),
}
