-- 계정과 세션 (SRV-129, D-182 A 게스트 우선): 익명 계정 + 복구 코드 + 불투명 세션 토큰. 개인정보는 담지 않는다.
-- 복구 코드와 세션 토큰의 평문은 저장하지 않는다. 적용한 마이그레이션은 고치지 않는다.

CREATE TABLE accounts (
    account_id      text   PRIMARY KEY,
    -- 복구 코드의 앞부분(비밀 아님): 느린 해시라 해시로는 찾을 수 없어 이 값으로 행을 찾고 나머지를 검증한다.
    recovery_lookup text   NOT NULL UNIQUE,
    -- 복구 코드 비밀 부분의 argon2id PHC 문자열 (솔트·비용 포함).
    recovery_hash   text   NOT NULL,
    created_at_ms   bigint NOT NULL
);

CREATE TABLE account_sessions (
    -- 세션 토큰의 SHA-256 (토큰은 무작위 256비트라 빠른 해시로 충분하다).
    token_hash    bytea  PRIMARY KEY,
    account_id    text   NOT NULL REFERENCES accounts (account_id) ON DELETE CASCADE,
    created_at_ms bigint NOT NULL,
    last_used_ms  bigint NOT NULL,
    expires_at_ms bigint NOT NULL
);

CREATE INDEX account_sessions_expiry ON account_sessions (expires_at_ms);
CREATE INDEX account_sessions_account ON account_sessions (account_id);
