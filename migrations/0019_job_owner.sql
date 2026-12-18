-- 예약 작업의 캐릭터 (SRV-512, D-185): 개인 작업(이동 도착·조우 판정·휴식 …)은 어느 캐릭터의 것인지 적는다.
-- NULL = 월드 공유 작업(세력 틱 등)이거나 캐릭터 도입 전에 저장된 작업(엔진이 읽을 때 기본 캐릭터의 것으로 본다).
-- 적용한 마이그레이션은 고치지 않는다 (sqlx 가 체크섬으로 거절한다).

ALTER TABLE scheduler_jobs ADD COLUMN owner_character_id bigint;
