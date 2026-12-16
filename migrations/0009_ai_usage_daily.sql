-- AI 사용량 일별 집계 (SRV-177, D-118): (월드, 날짜, 계층, 공급자, 모델, 모드)별 호출·토큰·비용·폴백·실패·지연.
-- 비용은 호출 당시의 단가로 계산해 더한 값(micro-USD)이라 단가 파일이 바뀌어도 과거 행은 변하지 않는다.
-- 날짜는 UTC 실제 날짜다 (서버 시간 배속과 무관). 적용한 마이그레이션은 고치지 않는다.

CREATE TABLE ai_usage_daily (
    world_id        text    NOT NULL,
    day             date    NOT NULL,
    layer           text    NOT NULL,   -- world | chief | individual
    provider        text    NOT NULL,   -- 폴백처럼 모르면 빈 문자열
    model           text    NOT NULL,
    mode            text    NOT NULL,   -- live | replay | mock
    calls           bigint  NOT NULL DEFAULT 0,
    errors          bigint  NOT NULL DEFAULT 0,
    fallbacks       bigint  NOT NULL DEFAULT 0,
    tokens_in       bigint  NOT NULL DEFAULT 0,
    tokens_out      bigint  NOT NULL DEFAULT 0,
    cost_micro_usd  bigint  NOT NULL DEFAULT 0,
    unpriced_calls  bigint  NOT NULL DEFAULT 0,
    simulated_calls bigint  NOT NULL DEFAULT 0,
    latency_ms_sum  bigint  NOT NULL DEFAULT 0,
    latency_ms_max  bigint  NOT NULL DEFAULT 0,
    PRIMARY KEY (world_id, day, layer, provider, model, mode)
);
