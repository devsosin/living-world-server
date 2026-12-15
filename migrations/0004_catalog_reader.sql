-- 읽기 전용 역할 (design/27): `catalog` 스키마를 SELECT 만 할 수 있다. 에이전트가 8702 DB 에서 `SET ROLE catalog_reader` 뒤 질의한다.
-- 역할은 클러스터 전체에 있으므로 이미 있으면 만들지 않는다 (시험이 DB 를 여러 개 만든다). 로그인 권한은 없다.

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'catalog_reader') THEN
        CREATE ROLE catalog_reader NOLOGIN;
    END IF;
END
$$;

GRANT USAGE ON SCHEMA catalog TO catalog_reader;
GRANT SELECT ON ALL TABLES IN SCHEMA catalog TO catalog_reader;
ALTER DEFAULT PRIVILEGES IN SCHEMA catalog GRANT SELECT ON TABLES TO catalog_reader;
