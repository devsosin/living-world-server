-- 월드 운영 상태 (SRV-78, D-194): 일시정지 여부. 재시작해도 이어지고, 바뀔 때마다 admin_audit 에 한 줄이 같은 트랜잭션으로 남는다.
-- 적용한 마이그레이션은 고치지 않는다.

CREATE TABLE world_control (
    world_id      text    PRIMARY KEY,
    paused        boolean NOT NULL,
    changed_at_ms bigint  NOT NULL
);
