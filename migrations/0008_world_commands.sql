-- 내부 명령 큐 (SRV-66, D-105 A): 워커(scheduler-worker·ai-worker)가 world-engine 에 명령을 제출하는 길.
-- 멱등 키가 같으면 한 번만 들어가고(워커가 둘 떠도 같은 명령이 두 번 커밋되지 않는다), 집어 간 워커는
-- lease 를 가지며 만료되면 다른 처리자가 다시 집는다. 끝난 행은 워커가 주기적으로 지운다.
-- 적용한 마이그레이션은 고치지 않는다 (sqlx 가 체크섬으로 거절한다). 바꿀 땐 새 번호의 파일을 더한다.

CREATE TABLE world_commands (
    id              bigserial PRIMARY KEY,
    world_id        text   NOT NULL,
    kind            text   NOT NULL,
    payload         jsonb  NOT NULL DEFAULT '{}'::jsonb,
    idempotency_key text   NOT NULL,
    status          text   NOT NULL DEFAULT 'queued'
                    CHECK (status IN ('queued', 'leased', 'done', 'failed')),
    attempts        integer NOT NULL DEFAULT 0,
    leased_by       text,
    lease_until_ms  bigint,
    result          jsonb,
    created_ms      bigint NOT NULL,
    finished_ms     bigint,
    UNIQUE (world_id, idempotency_key)
);

CREATE INDEX world_commands_pending ON world_commands (world_id, status, id);
