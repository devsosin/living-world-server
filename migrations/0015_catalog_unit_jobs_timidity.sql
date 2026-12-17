-- 용병·병사 직업의 라인별 겁 (design/34 H-1, D-158 A, SRV-446): 값을 코드 상수에서 `unit_jobs` 행(`data.timidity`)으로 옮긴다.
-- 칼럼은 jsonb 라 구조는 그대로다. 이미 올라간 행에는 라인별 지금 값(검 30·방패 20·척후 50·마법 60)을 채우고,
-- 이후 행은 0~100 의 숫자 겁이 있어야 한다는 검사를 건다.
UPDATE catalog.unit_jobs
SET data = data || jsonb_build_object(
    'timidity',
    CASE data->>'line'
        WHEN 'sword' THEN 30
        WHEN 'shield' THEN 20
        WHEN 'scout' THEN 50
        WHEN 'magic' THEN 60
        ELSE 50
    END
)
WHERE NOT (data ? 'timidity');

ALTER TABLE catalog.unit_jobs
    ADD CONSTRAINT unit_jobs_timidity_check
    CHECK (jsonb_typeof(data->'timidity') = 'number' AND (data->>'timidity')::numeric BETWEEN 0 AND 100);
