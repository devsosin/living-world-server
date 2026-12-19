-- 채팅 차단·신고·음소거 (SRV-133 #518, D-192·D-193 A): 신고는 기록만 하고 운영자가 관리자 경로로 수동 처리한다.
-- 차단은 받는 쪽 계정 기준이다. 음소거 설정·해제는 같은 트랜잭션으로 admin_audit 에 남는다. 적용한 마이그레이션은 고치지 않는다.

CREATE TABLE chat_blocks (
    world_id             text   NOT NULL,
    account_id           text   NOT NULL,
    blocked_character_id bigint NOT NULL,
    at_ms                bigint NOT NULL,
    PRIMARY KEY (world_id, account_id, blocked_character_id)
);

CREATE TABLE chat_reports (
    id                 bigserial PRIMARY KEY,
    world_id           text   NOT NULL,
    at_ms              bigint NOT NULL,
    reporter_account   text,
    reporter_character bigint NOT NULL,
    target_character   bigint NOT NULL,
    channel            text   NOT NULL,
    message_id         bigint NOT NULL,
    message_text       text   NOT NULL,
    message_at_ms      bigint NOT NULL,
    reason             text   NOT NULL
);

-- 같은 사람이 같은 글을 되풀이해 신고해도 한 건이다 (메시지 번호는 시각에서 시작해 재시작 뒤에도 겹치지 않는다).
CREATE UNIQUE INDEX chat_reports_once ON chat_reports (world_id, reporter_character, message_id);
CREATE INDEX chat_reports_by_world ON chat_reports (world_id, id DESC);

CREATE TABLE chat_mutes (
    world_id     text   NOT NULL,
    character_id bigint NOT NULL,
    kind         text   NOT NULL,
    reason       text   NOT NULL,
    since_ms     bigint NOT NULL,
    until_ms     bigint,
    PRIMARY KEY (world_id, character_id)
);
