-- 세력·영토·사건 상태 (SRV-39): 월드당 가변 상태. 정의(이름·상한)는 정적 월드 데이터에 있고 여기엔 자원·통제 상태와
-- 사건(기여 포함)을 문서로 둔다. 저장본과 같은 트랜잭션에서 통째로 바꾼다 (이벤트 로그가 변화의 기록이다).
-- 적용한 마이그레이션은 고치지 않는다 (sqlx 가 체크섬으로 거절한다). 바꿀 땐 새 번호의 파일을 더한다.

CREATE TABLE world_factions (
    world_id   text   NOT NULL,
    faction_id text   NOT NULL,
    ordinal    bigint NOT NULL,
    tag        text   NOT NULL DEFAULT '',
    doc        jsonb  NOT NULL,
    PRIMARY KEY (world_id, faction_id)
);

CREATE TABLE world_territories (
    world_id  text   NOT NULL,
    region_id text   NOT NULL,
    ordinal   bigint NOT NULL,
    tag       text   NOT NULL DEFAULT '',
    doc       jsonb  NOT NULL,
    PRIMARY KEY (world_id, region_id)
);

-- 사건: 진행 중이거나 최근 끝난 것만 든다 (오래된 것은 엔진이 잊는다). 종결 사건은 이벤트 로그에 남는다.
CREATE TABLE world_incidents (
    world_id text   NOT NULL,
    event_id text   NOT NULL,
    ordinal  bigint NOT NULL,
    tag      text   NOT NULL,   -- 사건 상태 (proposed·active·resolved·expired·cancelled)
    doc      jsonb  NOT NULL,
    PRIMARY KEY (world_id, event_id)
);
CREATE INDEX world_incidents_open ON world_incidents (world_id, tag);
