-- 캐릭터별 개인 상태 (SRV-511, D-185): 월드 공유 상태는 world_snapshots.state, 개인 상태는 캐릭터마다 한 행.
-- 적용한 마이그레이션은 고치지 않는다 (sqlx 가 체크섬으로 거절한다). 바꿀 땐 새 번호의 파일을 더한다.
--
-- 기존 단일 캐릭터는 이 마이그레이션이 건드리지 않는다: 옛 저장본(world_snapshots.state 안에 개인 상태가 같이 있음)은
-- 엔진이 첫 저장 때 이 표로 옮긴다 (같은 트랜잭션, 소유 계정 없음). 그 전까지는 옛 문서가 그대로 읽힌다.

CREATE TABLE world_characters (
    world_id         text        NOT NULL,
    character_id     bigint      NOT NULL,
    -- 소유 계정. NULL = 계정 도입 전부터 있던 캐릭터 (D-184: 관리자 claim 으로만 묶는다). 상태 저장은 이 열을 건드리지 않는다.
    owner_account_id text,
    doc              jsonb       NOT NULL,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (world_id, character_id)
);

CREATE INDEX world_characters_owner ON world_characters (world_id, owner_account_id)
    WHERE owner_account_id IS NOT NULL;
