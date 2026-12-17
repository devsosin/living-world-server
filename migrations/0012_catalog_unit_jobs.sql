-- 용병·사병 직업 표 (design/33 "용병·사병의 직업", D-139 B, SRV-368). 다른 카탈로그 표와 같은 모양이고 읽기 전용 역할 권한은 0004 의 기본 권한이 준다.
CREATE TABLE catalog.unit_jobs (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

GRANT SELECT ON catalog.unit_jobs TO catalog_reader;
