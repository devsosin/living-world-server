-- AI 제안 검토 큐 (SRV-179, D-110·D-111): 제안은 여기 쌓이고 관리자가 승인·거부·수정한 뒤에만 엔진이 다시 검증해 적용한다.
-- 결정마다 감사 기록을 같은 트랜잭션에서 남기고 지우지 않는다. 적용한 마이그레이션은 고치지 않는다.

CREATE TABLE review_proposals (
    id          bigserial PRIMARY KEY,
    world_id    text   NOT NULL,
    -- 제안 봉투의 멱등 키: 같은 제안은 한 번만 큐에 들어간다.
    proposal_id text   NOT NULL,
    layer       text   NOT NULL,
    payload     jsonb  NOT NULL,
    status      text   NOT NULL DEFAULT 'pending'
                CHECK (status IN ('pending', 'approved', 'applied', 'rejected', 'invalid')),
    created_ms  bigint NOT NULL,
    decided_ms  bigint,
    note        text,
    UNIQUE (world_id, proposal_id)
);

CREATE INDEX review_proposals_by_status ON review_proposals (world_id, status, id);

CREATE TABLE review_proposal_audit (
    id             bigserial PRIMARY KEY,
    review_id      bigint NOT NULL REFERENCES review_proposals (id),
    at_ms          bigint NOT NULL,
    action         text   NOT NULL
                   CHECK (action IN ('submitted', 'edited', 'approved', 'rejected', 'applied', 'invalid')),
    payload_before jsonb,
    payload_after  jsonb,
    note           text
);

CREATE INDEX review_proposal_audit_by_review ON review_proposal_audit (review_id, id);
