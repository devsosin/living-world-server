-- ai-worker 상태 보고 (SRV-345, 결정 D-900): 월드당 한 행을 ai-worker 가 주기적으로 덮어쓰고, 엔진 GET /api/ai/status 가 읽어 합친다.
-- 차단기 순간 상태·24시간 예산·지연 분포는 일 집계로 만들 수 없어 최신 스냅샷만 둔다. 적용한 마이그레이션은 고치지 않는다.

CREATE TABLE ai_worker_status (
    world_id      text   PRIMARY KEY,
    updated_at_ms bigint NOT NULL,
    status        jsonb  NOT NULL
);
