//! 세션 토큰·복구 코드·계정 ID 의 생성과 해시. 평문은 이 모듈을 나가 응답에만 실리고, 저장소에는 해시만 간다.
//!
//! - 세션 토큰: 무작위 256비트(16진 64자). 저장은 SHA-256 (되돌릴 수 없고 엔트로피가 커서 빠른 해시로 충분하다).
//! - 복구 코드: Crockford base32 30자(`XXXXX-XXXXX-…`). 앞 10자는 행을 찾는 열쇠(비밀 아님), 뒤 20자(100비트)가 비밀이고
//!   argon2id 로 해시해 둔다. 느린 해시는 해시로 행을 찾을 수 없어 이 둘로 나눈다.

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use living_world_domain::ids::AccountId;
use living_world_protocol::Secret;
use living_world_storage::{NewAccount, NewSession, TokenHash};
use sha2::{Digest, Sha256};

/// Crockford base32 (I·L·O·U 없음).
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// 복구 코드 길이 (정규화 뒤).
const CODE_LEN: usize = 30;

/// 앞 `LOOKUP_LEN` 자는 찾기용 열쇠다.
const LOOKUP_LEN: usize = 10;

/// 사람이 옮겨 적기 쉽게 나누는 묶음 길이.
const GROUP_LEN: usize = 5;

const TOKEN_BYTES: usize = 32;
const ACCOUNT_ID_BYTES: usize = 16;

/// 난수 원천 오류 (운영체제 난수를 못 읽는 경우뿐이다).
#[derive(Debug, thiserror::Error)]
pub enum CredentialError {
    #[error("난수를 얻지 못했다")]
    Random,
    #[error("복구 코드를 해시하지 못했다")]
    Hash,
}

/// 새 게스트 계정의 평문(응답용)과 저장용 값.
#[derive(Debug)]
pub struct IssuedAccount {
    pub stored: NewAccount,
    pub session_token: Secret,
    pub recovery_code: Secret,
}

/// 새 세션의 평문(응답용)과 저장용 값.
#[derive(Debug)]
pub struct IssuedSession {
    pub stored: NewSession,
    pub token: Secret,
}

/// 복구 코드를 정규화해 둘로 나눈 것.
#[derive(Debug, PartialEq, Eq)]
pub struct ParsedCode {
    normalized: String,
}

impl ParsedCode {
    /// 대소문자·하이픈·공백을 무시하고, 헷갈리는 글자(I·L → 1, O → 0)를 바로잡는다. 길이·글자가 틀리면 `None`.
    pub fn parse(input: &str) -> Option<ParsedCode> {
        let normalized: String = input
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(|c| match c.to_ascii_uppercase() {
                'I' | 'L' => '1',
                'O' => '0',
                other => other,
            })
            .collect();
        let valid =
            normalized.len() == CODE_LEN && normalized.bytes().all(|b| ALPHABET.contains(&b));
        valid.then_some(ParsedCode { normalized })
    }

    /// 행을 찾는 열쇠.
    pub fn lookup(&self) -> &str {
        &self.normalized[..LOOKUP_LEN]
    }

    fn secret(&self) -> &str {
        &self.normalized[LOOKUP_LEN..]
    }

    /// 저장된 해시와 맞는가 (argon2 의 상수 시간 비교).
    pub fn matches(&self, stored_hash: &str) -> bool {
        PasswordHash::new(stored_hash).is_ok_and(|parsed| {
            Argon2::default()
                .verify_password(self.secret().as_bytes(), &parsed)
                .is_ok()
        })
    }
}

/// 새 게스트 계정을 발급한다 (느린 해시를 하므로 블로킹 스레드에서 부른다).
///
/// # Errors
/// 난수를 못 얻거나 해시에 실패했을 때.
pub fn issue_account(now_ms: u64, ttl_ms: u64) -> Result<IssuedAccount, CredentialError> {
    let code = random_code()?;
    let parsed = ParsedCode::parse(&code).ok_or(CredentialError::Random)?;
    let recovery_hash = Argon2::default()
        .hash_password(parsed.secret().as_bytes())
        .map_err(|_| CredentialError::Hash)?
        .to_string();
    let session = issue_session(now_ms, ttl_ms)?;
    Ok(IssuedAccount {
        stored: NewAccount {
            id: AccountId::new(format!("acc_{}", hex(&random::<ACCOUNT_ID_BYTES>()?))),
            recovery_lookup: parsed.lookup().to_owned(),
            recovery_hash,
            session: session.stored,
        },
        session_token: session.token,
        recovery_code: Secret::new(grouped(&code)),
    })
}

/// 새 세션 토큰을 발급한다.
///
/// # Errors
/// 난수를 못 얻었을 때.
pub fn issue_session(now_ms: u64, ttl_ms: u64) -> Result<IssuedSession, CredentialError> {
    let token = hex(&random::<TOKEN_BYTES>()?);
    Ok(IssuedSession {
        stored: NewSession {
            token_hash: hash_token(&token),
            expires_at_ms: now_ms.saturating_add(ttl_ms),
        },
        token: Secret::new(token),
    })
}

/// 요청으로 온 토큰의 저장용 해시.
pub fn hash_token(token: &str) -> TokenHash {
    Sha256::digest(token.as_bytes()).into()
}

/// 없는 열쇠로 온 시도도 같은 시간이 들게 하는 가짜 검증 (계정이 있는지 시간으로 알아내지 못하게 한다).
pub fn burn_verify(code: &ParsedCode) {
    use std::sync::OnceLock;
    static DECOY: OnceLock<String> = OnceLock::new();
    let hash = DECOY.get_or_init(|| {
        Argon2::default()
            .hash_password(b"decoy")
            .map(|hash| hash.to_string())
            .unwrap_or_default()
    });
    let _ = code.matches(hash);
}

fn random<const N: usize>() -> Result<[u8; N], CredentialError> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|_| CredentialError::Random)?;
    Ok(bytes)
}

fn random_code() -> Result<String, CredentialError> {
    // 256 은 32 의 배수라 `& 31` 이 치우치지 않는다.
    Ok(random::<CODE_LEN>()?
        .iter()
        .map(|byte| char::from(ALPHABET[usize::from(byte & 31)]))
        .collect())
}

/// `XXXXX-XXXXX-…` 꼴.
fn grouped(code: &str) -> String {
    code.as_bytes()
        .chunks(GROUP_LEN)
        .map(|chunk| String::from_utf8_lossy(chunk))
        .collect::<Vec<_>>()
        .join("-")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests;
