-- 카탈로그(design/27, D-047): 종·아이템·스킬 등 정적 정의를 `public`(월드·플레이어 상태)과 분리한 스키마에 둔다.
-- 원본은 저장소의 시드 파일(`catalog/seed/`)이고 이 표는 그 적용 결과다. 추가 전용: 적용한 파일은 고치지 않는다.

CREATE SCHEMA catalog;

CREATE TABLE catalog.species (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

CREATE TABLE catalog.items (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

CREATE TABLE catalog.skills (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

CREATE TABLE catalog.unit_skills (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

CREATE TABLE catalog.classes (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

CREATE TABLE catalog.variant_titles (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

CREATE TABLE catalog.variant_traits (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

CREATE TABLE catalog.dungeons (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

CREATE TABLE catalog.drop_tables (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

CREATE TABLE catalog.shops (
    id         text        PRIMARY KEY,
    data       jsonb       NOT NULL,
    version    integer     NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now(),
    retired_at timestamptz
);

-- 이 DB 의 변경 번호와 마지막 적용 내용 (한 행). catalog_version 은 적용 때 내용이 바뀌면 +1 이다.
CREATE TABLE catalog.meta (
    singleton       boolean     PRIMARY KEY DEFAULT true CHECK (singleton),
    catalog_version integer     NOT NULL,
    content_hash    text        NOT NULL,
    source_commit   text,
    applied_at      timestamptz NOT NULL DEFAULT now()
);

INSERT INTO catalog.meta (catalog_version, content_hash) VALUES (0, '');

-- 적용 때 달라진 행 하나당 한 줄. op: insert · update · retire.
CREATE TABLE catalog.changes (
    version       integer     NOT NULL,
    table_name    text        NOT NULL,
    id            text        NOT NULL,
    op            text        NOT NULL CHECK (op IN ('insert', 'update', 'retire')),
    before        jsonb,
    after         jsonb,
    at            timestamptz NOT NULL DEFAULT now(),
    source_commit text,
    PRIMARY KEY (version, table_name, id)
);
