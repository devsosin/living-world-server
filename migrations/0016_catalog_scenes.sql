-- 장면 표 (design/30 1절, D-090 B, SRV-147). 다른 카탈로그 표와 같은 모양이고 읽기 전용 역할 권한은 0004 의 기본 권한이 준다.
CREATE TABLE catalog.scenes (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

GRANT SELECT ON catalog.scenes TO catalog_reader;
