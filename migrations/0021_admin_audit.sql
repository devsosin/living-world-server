-- 관리자 조작 감사 기록 (SRV-513, D-184): 소유 장부를 바꾸는 조작은 변경과 같은 트랜잭션으로 한 줄을 남기고 지우지 않는다.
-- 비밀(관리자 토큰)은 담지 않는다. 적용한 마이그레이션은 고치지 않는다.

CREATE TABLE admin_audit (
    id       bigserial PRIMARY KEY,
    world_id text   NOT NULL,
    at_ms    bigint NOT NULL,
    action   text   NOT NULL,
    subject  text   NOT NULL,
    detail   jsonb  NOT NULL
);

CREATE INDEX admin_audit_by_world ON admin_audit (world_id, id DESC);
