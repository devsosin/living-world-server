-- 전투 기록 (SRV-151, design/31): 전투 하나 = 한 행. 재생 본문(payload, zstd)과 서버 전용 seed_log(D-095 C)를 함께 둔다.
-- seed_log 는 재생 API 가 읽지 않는다 (버그 재현·검증·밸런스 패치 확인용). 보관 정리는 앱이 한다 (캐릭터당 개수·90일).
-- 적용한 마이그레이션은 고치지 않는다 (sqlx 가 체크섬으로 거절한다). 바꿀 땐 새 번호의 파일을 더한다.

CREATE TABLE battle_records (
    world_id         text    NOT NULL,
    battle_id        bigint  NOT NULL,
    character_id     bigint  NOT NULL,
    ended_at_ms      bigint  NOT NULL,   -- 전투가 끝난 실시간 (유닉스 밀리초)
    rule_version     integer NOT NULL,
    protocol_version integer NOT NULL,
    format_version   integer NOT NULL,
    units            integer NOT NULL,
    ticks            integer NOT NULL,
    result           jsonb   NOT NULL,
    summary          text    NOT NULL,
    highlight        boolean NOT NULL,   -- 보스·던전 보스 방·대규모: 보호 슬롯 대상
    place            jsonb,              -- 전투가 벌어진 곳 {x, y, region} (플레이 로그와 같다)
    size_bytes       bigint  NOT NULL,
    payload          bytea   NOT NULL,
    seed_log         bytea   NOT NULL,
    PRIMARY KEY (world_id, battle_id)
);

CREATE INDEX battle_records_by_character
    ON battle_records (world_id, character_id, highlight, battle_id DESC);
CREATE INDEX battle_records_by_age ON battle_records (ended_at_ms);
