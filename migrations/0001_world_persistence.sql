-- 월드 영속 (SRV-34, D-001 A): 이벤트 로그(추가 전용), 월드 스냅샷, 예약 작업, 배회 개체 상태.
-- 적용한 마이그레이션은 고치지 않는다 (sqlx 가 체크섬으로 거절한다). 바꿀 땐 새 번호의 파일을 더한다.

-- 확정 이벤트: 월드마다 seq 가 1 씩 늘며 이어진다. UPDATE·DELETE 는 막는다.
CREATE TABLE world_events (
    world_id      text        NOT NULL,
    seq           bigint      NOT NULL CHECK (seq > 0),
    state_version bigint      NOT NULL,
    text          text        NOT NULL,
    body          jsonb       NOT NULL,
    recorded_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (world_id, seq)
);

CREATE FUNCTION world_events_append_only() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'world_events 는 추가 전용이다 (% 거절)', TG_OP;
END;
$$;

CREATE TRIGGER world_events_no_change
    BEFORE UPDATE OR DELETE ON world_events
    FOR EACH ROW EXECUTE FUNCTION world_events_append_only();

-- 월드 스냅샷: 월드당 한 행(가장 최근). 이벤트와 같은 트랜잭션으로 쓰므로 last_seq 가 로그와 어긋나지 않는다.
CREATE TABLE world_snapshots (
    world_id      text             PRIMARY KEY,
    last_seq      bigint           NOT NULL,
    state_version bigint           NOT NULL,
    game_time     bigint           NOT NULL,
    time_scale    double precision NOT NULL,
    clock_running boolean          NOT NULL,
    saved_at_ms   bigint           NOT NULL,
    state         jsonb            NOT NULL,
    updated_at    timestamptz      NOT NULL DEFAULT now()
);

-- 예약 작업 큐: (due, ordinal) 순서가 처리 순서다.
CREATE TABLE scheduler_jobs (
    world_id text   NOT NULL,
    ordinal  bigint NOT NULL,
    due      bigint NOT NULL,
    kind     text   NOT NULL,
    PRIMARY KEY (world_id, ordinal)
);
CREATE INDEX scheduler_jobs_due ON scheduler_jobs (world_id, due, ordinal);

-- 배회 개체의 생존 상태 (정의는 정적 월드 데이터, 여기엔 재생 시각만).
CREATE TABLE roamer_states (
    world_id   text   NOT NULL,
    roamer_id  bigint NOT NULL,
    respawn_at bigint,
    PRIMARY KEY (world_id, roamer_id)
);
