-- 주점 용병 후보 표 (design/24·27, D-087 B). 다른 카탈로그 표와 같은 모양이고 읽기 전용 역할 권한은 0004 의 기본 권한이 준다.
CREATE TABLE catalog.taverns (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

GRANT SELECT ON catalog.taverns TO catalog_reader;
