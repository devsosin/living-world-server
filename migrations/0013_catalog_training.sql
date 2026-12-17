-- 수련 활동표 (design/33 "수련", design/34 D-146 C, SRV-404). 다른 카탈로그 표와 같은 모양이고 읽기 전용 역할 권한은 0004 의 기본 권한이 준다.
CREATE TABLE catalog.training (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

GRANT SELECT ON catalog.training TO catalog_reader;
