-- 이벤트 연출 서술 영속 (SRV-166 후속 #329, D-108): AI 가 만든 서술(`source: "ai"`)을 본문과 따로 저장해 재시작 뒤에도
-- 같은 `source` 로 되살린다. 템플릿 서술은 `text` 로 다시 채울 수 있어 NULL 로 둔다. world_events 는 추가 전용이라
-- 새 행에만 쓰고 옛 행은 NULL(= 템플릿)로 남는다. 적용한 마이그레이션은 고치지 않는다.

ALTER TABLE world_events ADD COLUMN staging jsonb;
