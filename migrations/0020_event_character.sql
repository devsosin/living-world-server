-- 이벤트 로그를 캐릭터별로 나눈다 (SRV-516, D-185): 순번(seq)은 캐릭터마다 1 부터 이어지고, 월드 사건은 모든 캐릭터의 기록에 남는다.
-- 적용한 마이그레이션은 고치지 않는다 (sqlx 가 체크섬으로 거절한다). 바꿀 땐 새 번호의 파일을 더한다.
--
-- 기존 이벤트는 기본 캐릭터(번호가 가장 작은 캐릭터)의 것이다: 이 마이그레이션 전에는 그 캐릭터의 기록만 저장했다.
-- 캐릭터 행이 아직 없는 옛 저장본은 월드 문서의 캐릭터를 쓰고, 그것도 없으면 0 이다.

ALTER TABLE world_events ADD COLUMN character_id bigint;

-- 추가 전용 트리거는 열을 채우는 이 한 번의 UPDATE 동안만 끈다 (이벤트의 내용은 바꾸지 않는다).
ALTER TABLE world_events DISABLE TRIGGER world_events_no_change;
UPDATE world_events e SET character_id = COALESCE(
    (SELECT min(c.character_id) FROM world_characters c WHERE c.world_id = e.world_id),
    (SELECT (s.state -> 'character' -> 'id')::bigint FROM world_snapshots s WHERE s.world_id = e.world_id),
    0
);
ALTER TABLE world_events ENABLE TRIGGER world_events_no_change;

ALTER TABLE world_events ALTER COLUMN character_id SET NOT NULL;
ALTER TABLE world_events DROP CONSTRAINT world_events_pkey;
ALTER TABLE world_events ADD PRIMARY KEY (world_id, character_id, seq);
