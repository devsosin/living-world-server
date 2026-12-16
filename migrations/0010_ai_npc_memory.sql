-- NPC 기억 (SRV-349, design/08): ai-worker 가 이벤트에서 파생한 요약(대화 횟수·메모)을 재시작에도 남긴다.
-- 권위 있는 월드 상태가 아니라 AI 대사 컨텍스트용이라 엔진 상태 문서와 분리한 별도 표다. 적용한 마이그레이션은 고치지 않는다.

CREATE TABLE ai_npc_memory (
    world_id   text   NOT NULL,
    npc_id     text   NOT NULL,
    talks      bigint NOT NULL DEFAULT 0,
    notes      jsonb  NOT NULL DEFAULT '[]',
    counted    text,                         -- 마지막으로 센 대화 ID (같은 대화를 두 번 세지 않는다)
    PRIMARY KEY (world_id, npc_id)
);
