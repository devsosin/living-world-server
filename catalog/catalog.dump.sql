-- catalog 스키마 덤프 (stable). 생성: scripts/catalog-dump.sh — 직접 고치지 않는다.
-- 시드(catalog/seed)에서 만들어지는 파생물이다. public 스키마는 들어 있지 않다.
--
-- PostgreSQL database dump
--



SET statement_timeout = 0;
SET lock_timeout = 0;
SET idle_in_transaction_session_timeout = 0;
SET client_encoding = 'UTF8';
SET standard_conforming_strings = on;
SELECT pg_catalog.set_config('search_path', '', false);
SET check_function_bodies = false;
SET xmloption = content;
SET client_min_messages = warning;
SET row_security = off;

--
-- Name: catalog; Type: SCHEMA; Schema: -; Owner: -
--

CREATE SCHEMA catalog;


SET default_tablespace = '';

SET default_table_access_method = heap;

--
-- Name: changes; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.changes (
    version integer NOT NULL,
    table_name text NOT NULL,
    id text NOT NULL,
    op text NOT NULL,
    before jsonb,
    after jsonb,
    at timestamp with time zone DEFAULT now() NOT NULL,
    source_commit text,
    CONSTRAINT changes_op_check CHECK ((op = ANY (ARRAY['insert'::text, 'update'::text, 'retire'::text])))
);


--
-- Name: classes; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.classes (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: drop_tables; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.drop_tables (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: dungeons; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.dungeons (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: items; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.items (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: meta; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.meta (
    singleton boolean DEFAULT true NOT NULL,
    catalog_version integer NOT NULL,
    content_hash text NOT NULL,
    source_commit text,
    applied_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT meta_singleton_check CHECK (singleton)
);


--
-- Name: npcs; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.npcs (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: scenes; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.scenes (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: shops; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.shops (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: skills; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.skills (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: species; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.species (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: taverns; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.taverns (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: training; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.training (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: training_stages; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.training_stages (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: unit_jobs; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.unit_jobs (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone,
    CONSTRAINT unit_jobs_timidity_check CHECK (((jsonb_typeof((data -> 'timidity'::text)) = 'number'::text) AND ((((data ->> 'timidity'::text))::numeric >= (0)::numeric) AND (((data ->> 'timidity'::text))::numeric <= (100)::numeric))))
);


--
-- Name: unit_skills; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.unit_skills (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: variant_titles; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.variant_titles (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: variant_traits; Type: TABLE; Schema: catalog; Owner: -
--

CREATE TABLE catalog.variant_traits (
    id text NOT NULL,
    data jsonb NOT NULL,
    version integer DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    retired_at timestamp with time zone
);


--
-- Name: changes changes_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.changes
    ADD CONSTRAINT changes_pkey PRIMARY KEY (version, table_name, id);


--
-- Name: classes classes_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.classes
    ADD CONSTRAINT classes_pkey PRIMARY KEY (id);


--
-- Name: drop_tables drop_tables_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.drop_tables
    ADD CONSTRAINT drop_tables_pkey PRIMARY KEY (id);


--
-- Name: dungeons dungeons_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.dungeons
    ADD CONSTRAINT dungeons_pkey PRIMARY KEY (id);


--
-- Name: items items_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.items
    ADD CONSTRAINT items_pkey PRIMARY KEY (id);


--
-- Name: meta meta_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.meta
    ADD CONSTRAINT meta_pkey PRIMARY KEY (singleton);


--
-- Name: npcs npcs_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.npcs
    ADD CONSTRAINT npcs_pkey PRIMARY KEY (id);


--
-- Name: scenes scenes_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.scenes
    ADD CONSTRAINT scenes_pkey PRIMARY KEY (id);


--
-- Name: shops shops_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.shops
    ADD CONSTRAINT shops_pkey PRIMARY KEY (id);


--
-- Name: skills skills_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.skills
    ADD CONSTRAINT skills_pkey PRIMARY KEY (id);


--
-- Name: species species_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.species
    ADD CONSTRAINT species_pkey PRIMARY KEY (id);


--
-- Name: taverns taverns_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.taverns
    ADD CONSTRAINT taverns_pkey PRIMARY KEY (id);


--
-- Name: training training_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.training
    ADD CONSTRAINT training_pkey PRIMARY KEY (id);


--
-- Name: training_stages training_stages_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.training_stages
    ADD CONSTRAINT training_stages_pkey PRIMARY KEY (id);


--
-- Name: unit_jobs unit_jobs_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.unit_jobs
    ADD CONSTRAINT unit_jobs_pkey PRIMARY KEY (id);


--
-- Name: unit_skills unit_skills_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.unit_skills
    ADD CONSTRAINT unit_skills_pkey PRIMARY KEY (id);


--
-- Name: variant_titles variant_titles_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.variant_titles
    ADD CONSTRAINT variant_titles_pkey PRIMARY KEY (id);


--
-- Name: variant_traits variant_traits_pkey; Type: CONSTRAINT; Schema: catalog; Owner: -
--

ALTER TABLE ONLY catalog.variant_traits
    ADD CONSTRAINT variant_traits_pkey PRIMARY KEY (id);


--
-- PostgreSQL database dump complete
--



INSERT INTO catalog.classes (id, data, version, updated_at, retired_at) VALUES ('adventurer', '{"id": "adventurer", "base": {"agi": 3, "int": 5, "str": 6, "vit": 8}, "kind": "starting", "name": "모험가", "order": 0, "growth": {"agi": 1000, "int": 2000, "str": 2000, "vit": 750}, "recommended_stat": "vit"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.classes (id, data, version, updated_at, retired_at) VALUES ('mage', '{"id": "mage", "base": {"agi": 3, "int": 10, "str": 1, "vit": 6}, "kind": "basic", "name": "마법사", "order": 2, "growth": {"agi": 1000, "int": 2000, "str": 0, "vit": 1250}, "requirements": [{"type": "weapon_proficiency", "level": 3, "weapon": "staff"}, {"type": "skill_discovered", "skill": "fireball"}], "recommended_stat": "int"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.classes (id, data, version, updated_at, retired_at) VALUES ('merchant', '{"id": "merchant", "kind": "advanced", "name": "상인", "order": 5, "grants_skill": "haggling", "requirements": [{"type": "skill_discovered", "skill": "trade_sense"}]}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.classes (id, data, version, updated_at, retired_at) VALUES ('ranger', '{"id": "ranger", "base": {"agi": 6, "int": 5, "str": 6, "vit": 8}, "kind": "basic", "name": "사수", "order": 4, "growth": {"agi": 500, "int": 1250, "str": 1500, "vit": 1500}, "requirements": [{"type": "weapon_proficiency", "level": 3, "weapon": "bow"}, {"type": "skill_discovered", "skill": "aimed_shot"}], "recommended_stat": "agi"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.classes (id, data, version, updated_at, retired_at) VALUES ('scout', '{"id": "scout", "base": {"agi": 6, "int": 6, "str": 4, "vit": 8}, "kind": "basic", "name": "정찰자", "order": 3, "growth": {"agi": 1000, "int": 1750, "str": 2000, "vit": 1500}, "requirements": [{"type": "weapon_proficiency", "level": 3, "weapon": "dagger"}, {"type": "skill_discovered", "skill": "scouting"}], "recommended_stat": "agi"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.classes (id, data, version, updated_at, retired_at) VALUES ('sentinel', '{"id": "sentinel", "kind": "advanced", "name": "파수꾼", "order": 6, "requirements": [{"type": "event_completed", "event": "gate_patrol"}]}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.classes (id, data, version, updated_at, retired_at) VALUES ('warrior', '{"id": "warrior", "base": {"agi": 2, "int": 3, "str": 7, "vit": 11}, "kind": "basic", "name": "전사", "order": 1, "growth": {"agi": 500, "int": 1000, "str": 1000, "vit": 2000}, "requirements": [{"type": "weapon_proficiency", "level": 3, "weapon": "sword"}, {"type": "skill_discovered", "skill": "power_strike"}], "recommended_stat": "str"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.drop_tables (id, data, version, updated_at, retired_at) VALUES ('bog_lurker', '{"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "spider_silk", "weight": 5}, {"max": 2, "min": 1, "item": "boar_tusk", "weight": 3}, {"item": "health_potion", "weight": 2}], "nothing": 1, "species": "bog_lurker"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.drop_tables (id, data, version, updated_at, retired_at) VALUES ('crypt_warden', '{"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "bone", "weight": 5}, {"max": 2, "min": 1, "item": "spider_silk", "weight": 3}, {"item": "health_potion", "weight": 2}], "nothing": 1, "species": "crypt_warden"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.drop_tables (id, data, version, updated_at, retired_at) VALUES ('forest_boar', '{"rolls": 1, "entries": [{"item": "boar_tusk", "weight": 5}, {"item": "bone", "weight": 3}, {"item": "food_pack", "weight": 2}, {"item": "leather_armor", "weight": 1}], "nothing": 2, "species": "forest_boar"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.drop_tables (id, data, version, updated_at, retired_at) VALUES ('mine_overseer', '{"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "iron_ore", "weight": 5}, {"max": 2, "min": 1, "item": "bone", "weight": 3}, {"item": "health_potion", "weight": 2}], "nothing": 1, "species": "mine_overseer"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.drop_tables (id, data, version, updated_at, retired_at) VALUES ('orc_scout', '{"rolls": 2, "entries": [{"item": "orc_fang", "weight": 5}, {"max": 2, "min": 1, "item": "iron_ore", "weight": 3}, {"item": "health_potion", "weight": 2}, {"item": "mana_potion", "weight": 1}, {"item": "iron_sword", "weight": 1}, {"item": "oak_staff", "weight": 1}, {"item": "steel_dagger", "weight": 1}, {"item": "longbow", "weight": 1}, {"item": "chain_mail", "weight": 1}, {"item": "power_band", "weight": 1}], "nothing": 3, "species": "orc_scout"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.drop_tables (id, data, version, updated_at, retired_at) VALUES ('orc_warchief', '{"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "orc_fang", "weight": 5}, {"max": 2, "min": 1, "item": "iron_ore", "weight": 3}, {"item": "health_potion", "weight": 2}], "nothing": 1, "species": "orc_warchief"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.drop_tables (id, data, version, updated_at, retired_at) VALUES ('tower_captain', '{"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "orc_fang", "weight": 5}, {"max": 2, "min": 1, "item": "iron_ore", "weight": 3}, {"item": "health_potion", "weight": 2}], "nothing": 1, "species": "tower_captain"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.drop_tables (id, data, version, updated_at, retired_at) VALUES ('wolf', '{"rolls": 1, "entries": [{"item": "wolf_pelt", "weight": 6}, {"item": "bone", "weight": 3}, {"item": "health_potion", "weight": 1}], "nothing": 2, "species": "wolf"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.dungeons (id, data, version, updated_at, retired_at) VALUES ('abandoned_mine', '{"id": "abandoned_mine", "name": "폐광", "edges": [["room_1", "room_2"], ["room_1", "room_3"], ["room_2", "room_4"], ["room_3", "room_4"], ["room_4", "room_5"], ["room_5", "room_6"]], "rooms": [{"id": "room_1", "kind": "combat", "text": "갱도 입구에서 인기척이 나더니 길을 막아선다.", "monsters": ["wolf", "wolf"]}, {"id": "room_2", "kind": "treasure", "text": "낡은 상자가 먼지를 뒤집어쓴 채 놓여 있다."}, {"id": "room_3", "kind": "trap", "text": "바닥의 돌판 사이로 가는 줄이 팽팽하게 당겨져 있다."}, {"id": "room_4", "kind": "combat", "text": "갱도 안쪽에서 짐승 냄새가 짙어진다.", "monsters": ["wolf", "wolf"]}, {"id": "room_5", "kind": "rest", "text": "마른 바닥에 불씨가 남은 쉴 만한 모퉁이가 있다."}, {"id": "room_6", "kind": "boss", "text": "갱도 깊은 곳, 광산 감독관이(가) 기다리고 있다.", "monsters": ["mine_overseer", "wolf"]}], "entrance": "hidden_abandoned_mine", "boss_room": "room_6", "reward_table": {"loot": {"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "bone", "weight": 4}, {"max": 2, "min": 1, "item": "iron_ore", "weight": 3}, {"item": "health_potion", "weight": 2}, {"item": "mana_potion", "weight": 1}], "nothing": 1}, "boss_exp": 300, "boss_item": "watcher_bow"}, "recommended_level": 2}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.dungeons (id, data, version, updated_at, retired_at) VALUES ('ancient_crypt', '{"id": "ancient_crypt", "name": "고대 지하 묘지", "edges": [["room_1", "room_2"], ["room_1", "room_3"], ["room_2", "room_4"], ["room_3", "room_5"], ["room_4", "room_6"], ["room_5", "room_6"], ["room_6", "room_7"], ["room_7", "room_8"]], "rooms": [{"id": "room_1", "kind": "combat", "text": "묘실로 내려서자마자 그림자가 움직인다.", "monsters": ["orc_scout", "orc_scout"]}, {"id": "room_2", "kind": "trap", "text": "천장에서 가는 모래가 흘러내린다. 무언가 걸려 있다."}, {"id": "room_3", "kind": "combat", "text": "갈라진 통로 너머에서 무기 소리가 들린다.", "monsters": ["orc_scout", "orc_scout"]}, {"id": "room_4", "kind": "treasure", "text": "부서진 벽감 안에 상자가 하나 남아 있다."}, {"id": "room_5", "kind": "rest", "text": "무너지지 않은 구석에 앉아 숨을 돌릴 수 있다."}, {"id": "room_6", "kind": "combat", "text": "두 길이 만나는 넓은 방, 누군가 지키고 있다.", "monsters": ["orc_scout", "orc_scout", "orc_scout"]}, {"id": "room_7", "kind": "treasure", "text": "방 끝 선반에 쓸 만한 물건이 흩어져 있다."}, {"id": "room_8", "kind": "boss", "text": "묘실 가장 깊은 곳, 묘지 수호자이(가) 길을 막는다.", "monsters": ["crypt_warden", "orc_scout", "orc_scout"]}], "entrance": "hidden_ancient_crypt", "boss_room": "room_8", "reward_table": {"loot": {"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "bone", "weight": 4}, {"max": 2, "min": 1, "item": "spider_silk", "weight": 3}, {"item": "health_potion", "weight": 2}, {"item": "mana_potion", "weight": 1}], "nothing": 1}, "boss_exp": 1400, "boss_item": "witch_staff"}, "recommended_level": 7}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.dungeons (id, data, version, updated_at, retired_at) VALUES ('collapsed_tower', '{"id": "collapsed_tower", "name": "무너진 망루", "edges": [["room_1", "room_2"], ["room_1", "room_3"], ["room_2", "room_4"], ["room_3", "room_5"], ["room_4", "room_6"], ["room_5", "room_6"], ["room_6", "room_7"], ["room_7", "room_8"]], "rooms": [{"id": "room_1", "kind": "combat", "text": "지하실로 내려서자마자 그림자가 움직인다.", "monsters": ["orc_scout", "orc_scout"]}, {"id": "room_2", "kind": "trap", "text": "천장에서 가는 모래가 흘러내린다. 무언가 걸려 있다."}, {"id": "room_3", "kind": "combat", "text": "갈라진 통로 너머에서 무기 소리가 들린다.", "monsters": ["wolf", "orc_scout"]}, {"id": "room_4", "kind": "treasure", "text": "부서진 벽감 안에 상자가 하나 남아 있다."}, {"id": "room_5", "kind": "rest", "text": "무너지지 않은 구석에 앉아 숨을 돌릴 수 있다."}, {"id": "room_6", "kind": "combat", "text": "두 길이 만나는 넓은 방, 누군가 지키고 있다.", "monsters": ["orc_scout", "wolf", "orc_scout"]}, {"id": "room_7", "kind": "treasure", "text": "방 끝 선반에 쓸 만한 물건이 흩어져 있다."}, {"id": "room_8", "kind": "boss", "text": "지하실 가장 깊은 곳, 망루 사령관이(가) 길을 막는다.", "monsters": ["tower_captain", "orc_scout", "wolf"]}], "entrance": "hidden_collapsed_tower", "boss_room": "room_8", "reward_table": {"loot": {"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "orc_fang", "weight": 4}, {"max": 2, "min": 1, "item": "iron_ore", "weight": 3}, {"item": "health_potion", "weight": 2}, {"item": "mana_potion", "weight": 1}], "nothing": 1}, "boss_exp": 840, "boss_item": "bloodfang_dagger"}, "recommended_level": 5}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.dungeons (id, data, version, updated_at, retired_at) VALUES ('orc_fortress', '{"id": "orc_fortress", "name": "오크 요새 지하", "edges": [["room_1", "room_2"], ["room_1", "room_3"], ["room_2", "room_4"], ["room_3", "room_5"], ["room_4", "room_6"], ["room_5", "room_6"], ["room_6", "room_7"], ["room_7", "room_8"]], "rooms": [{"id": "room_1", "kind": "combat", "text": "지하 통로로 내려서자마자 그림자가 움직인다.", "monsters": ["orc_scout", "orc_scout"]}, {"id": "room_2", "kind": "trap", "text": "천장에서 가는 모래가 흘러내린다. 무언가 걸려 있다."}, {"id": "room_3", "kind": "combat", "text": "갈라진 통로 너머에서 무기 소리가 들린다.", "monsters": ["orc_scout", "orc_scout"]}, {"id": "room_4", "kind": "treasure", "text": "부서진 벽감 안에 상자가 하나 남아 있다."}, {"id": "room_5", "kind": "rest", "text": "무너지지 않은 구석에 앉아 숨을 돌릴 수 있다."}, {"id": "room_6", "kind": "combat", "text": "두 길이 만나는 넓은 방, 누군가 지키고 있다.", "monsters": ["orc_scout", "orc_scout", "orc_scout"]}, {"id": "room_7", "kind": "treasure", "text": "방 끝 선반에 쓸 만한 물건이 흩어져 있다."}, {"id": "room_8", "kind": "boss", "text": "지하 통로 가장 깊은 곳, 오크 대족장이(가) 길을 막는다.", "monsters": ["orc_warchief", "orc_scout", "orc_scout"]}], "entrance": "hidden_orc_fortress", "boss_room": "room_8", "reward_table": {"loot": {"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "orc_fang", "weight": 4}, {"max": 2, "min": 1, "item": "iron_ore", "weight": 3}, {"item": "health_potion", "weight": 2}, {"item": "mana_potion", "weight": 1}], "nothing": 1}, "boss_exp": 2200, "boss_item": "chieftain_greatsword"}, "recommended_level": 9}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.dungeons (id, data, version, updated_at, retired_at) VALUES ('swamp_cave', '{"id": "swamp_cave", "name": "늪지 동굴", "edges": [["room_1", "room_2"], ["room_1", "room_3"], ["room_2", "room_4"], ["room_3", "room_4"], ["room_4", "room_5"], ["room_5", "room_6"]], "rooms": [{"id": "room_1", "kind": "combat", "text": "동굴 입구에서 인기척이 나더니 길을 막아선다.", "monsters": ["forest_boar", "forest_boar"]}, {"id": "room_2", "kind": "treasure", "text": "낡은 상자가 먼지를 뒤집어쓴 채 놓여 있다."}, {"id": "room_3", "kind": "trap", "text": "바닥의 돌판 사이로 가는 줄이 팽팽하게 당겨져 있다."}, {"id": "room_4", "kind": "combat", "text": "동굴 안쪽에서 짐승 냄새가 짙어진다.", "monsters": ["forest_boar", "forest_boar"]}, {"id": "room_5", "kind": "rest", "text": "마른 바닥에 불씨가 남은 쉴 만한 모퉁이가 있다."}, {"id": "room_6", "kind": "boss", "text": "동굴 깊은 곳, 늪지 괴물이(가) 기다리고 있다.", "monsters": ["bog_lurker", "forest_boar"]}], "entrance": "hidden_swamp_cave", "boss_room": "room_6", "reward_table": {"loot": {"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "boar_tusk", "weight": 4}, {"max": 2, "min": 1, "item": "spider_silk", "weight": 3}, {"item": "health_potion", "weight": 2}, {"item": "mana_potion", "weight": 1}], "nothing": 1}, "boss_exp": 500, "boss_item": "witch_staff"}, "recommended_level": 3}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('apprentice_staff', '{"id": "apprentice_staff", "kind": "equipment", "name": "견습 지팡이", "slot": "weapon", "bonus": {"attack": 1, "max_mp": 6}, "value": 20, "rarity": "common", "weapon_type": "staff", "required_level": 1}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('bloodfang_dagger', '{"id": "bloodfang_dagger", "kind": "equipment", "name": "혈아의 단검", "slot": "weapon", "bonus": {"attack": 7, "evasion": 4, "accuracy": 5}, "value": 260, "rarity": "rare", "weapon_type": "dagger", "required_level": 5}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('boar_tusk', '{"id": "boar_tusk", "kind": "material", "name": "멧돼지 엄니", "value": 10}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('bone', '{"id": "bone", "kind": "material", "name": "뼈", "value": 5}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('bone_charm', '{"id": "bone_charm", "kind": "equipment", "name": "뼈 부적", "slot": "accessory", "bonus": {"max_hp": 8}, "value": 40, "rarity": "common", "required_level": 1}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('chain_mail', '{"id": "chain_mail", "kind": "equipment", "name": "사슬 갑옷", "slot": "armor", "bonus": {"max_hp": 15, "defense": 4}, "value": 200, "rarity": "uncommon", "required_level": 4}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('chieftain_greatsword', '{"id": "chieftain_greatsword", "kind": "equipment", "name": "족장의 대검", "slot": "weapon", "bonus": {"attack": 9, "max_hp": 10}, "value": 260, "rarity": "rare", "weapon_type": "sword", "required_level": 5}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('dagger', '{"id": "dagger", "kind": "equipment", "name": "단검", "slot": "weapon", "bonus": {"attack": 1, "evasion": 1, "accuracy": 2}, "value": 20, "rarity": "common", "weapon_type": "dagger", "required_level": 1}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('focus_ring', '{"id": "focus_ring", "kind": "equipment", "name": "집중의 반지", "slot": "accessory", "bonus": {"accuracy": 3}, "value": 90, "rarity": "uncommon", "required_level": 2}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('food_pack', '{"id": "food_pack", "kind": "consumable", "name": "식량 꾸러미", "value": 25, "effect": {"food": 10}}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('healing_herb', '{"id": "healing_herb", "kind": "consumable", "name": "치유 약초", "value": 12, "effect": {"hp": 20}}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('health_potion', '{"id": "health_potion", "kind": "consumable", "name": "체력 물약", "value": 30, "effect": {"hp": 40}}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('hunting_bow', '{"id": "hunting_bow", "kind": "equipment", "name": "사냥 활", "slot": "weapon", "bonus": {"attack": 2, "accuracy": 1}, "value": 20, "rarity": "common", "weapon_type": "bow", "attack_range": 5, "required_level": 1}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('iron_ore', '{"id": "iron_ore", "kind": "material", "name": "광석", "value": 15}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('iron_sword', '{"id": "iron_sword", "kind": "equipment", "name": "철검", "slot": "weapon", "bonus": {"attack": 5}, "value": 100, "rarity": "uncommon", "weapon_type": "sword", "required_level": 3}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('leather_armor', '{"id": "leather_armor", "kind": "equipment", "name": "가죽 갑옷", "slot": "armor", "bonus": {"max_hp": 10, "defense": 2}, "value": 60, "rarity": "common", "required_level": 2}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('longbow', '{"id": "longbow", "kind": "equipment", "name": "장궁", "slot": "weapon", "bonus": {"attack": 4, "accuracy": 3}, "value": 100, "rarity": "uncommon", "weapon_type": "bow", "attack_range": 5, "required_level": 3}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('mage_robe', '{"id": "mage_robe", "kind": "equipment", "name": "마법사 로브", "slot": "armor", "bonus": {"max_mp": 15, "defense": 1}, "value": 150, "rarity": "uncommon", "required_level": 3}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('mana_potion', '{"id": "mana_potion", "kind": "consumable", "name": "마나 물약", "value": 30, "effect": {"mp": 30}}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('oak_staff', '{"id": "oak_staff", "kind": "equipment", "name": "참나무 지팡이", "slot": "weapon", "bonus": {"attack": 3, "max_mp": 12}, "value": 100, "rarity": "uncommon", "weapon_type": "staff", "required_level": 3}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('orc_fang', '{"id": "orc_fang", "kind": "material", "name": "오크 송곳니", "value": 12}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('power_band', '{"id": "power_band", "kind": "equipment", "name": "힘의 팔찌", "slot": "accessory", "bonus": {"attack": 2}, "value": 110, "rarity": "uncommon", "required_level": 3}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('scout_cloak', '{"id": "scout_cloak", "kind": "equipment", "name": "정찰 망토", "slot": "armor", "bonus": {"defense": 1, "evasion": 2}, "value": 40, "rarity": "common", "required_level": 1}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('spider_silk', '{"id": "spider_silk", "kind": "material", "name": "거미줄", "value": 25}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('steel_dagger', '{"id": "steel_dagger", "kind": "equipment", "name": "강철 단검", "slot": "weapon", "bonus": {"attack": 3, "evasion": 2, "accuracy": 3}, "value": 100, "rarity": "uncommon", "weapon_type": "dagger", "required_level": 3}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('watcher_bow', '{"id": "watcher_bow", "kind": "equipment", "name": "감시자의 활", "slot": "weapon", "bonus": {"attack": 8, "accuracy": 6}, "value": 260, "rarity": "rare", "weapon_type": "bow", "attack_range": 5, "required_level": 5}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('wind_pendant', '{"id": "wind_pendant", "kind": "equipment", "name": "바람 펜던트", "slot": "accessory", "bonus": {"evasion": 3}, "value": 90, "rarity": "uncommon", "required_level": 2}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('witch_staff', '{"id": "witch_staff", "kind": "equipment", "name": "늪마녀의 지팡이", "slot": "weapon", "bonus": {"attack": 6, "max_mp": 25}, "value": 260, "rarity": "rare", "weapon_type": "staff", "required_level": 5}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('wolf_pelt', '{"id": "wolf_pelt", "kind": "material", "name": "늑대 가죽", "value": 8}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.items (id, data, version, updated_at, retired_at) VALUES ('worn_sword', '{"id": "worn_sword", "kind": "equipment", "name": "낡은 검", "slot": "weapon", "bonus": {"attack": 2}, "value": 20, "rarity": "common", "weapon_type": "sword", "required_level": 1}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.npcs (id, data, version, updated_at, retired_at) VALUES ('class_instructor', '{"id": "class_instructor", "name": "교관 하이델", "role": "class_instructor", "traits": ["엄격함", "책임감", "말수가 적음"], "faction": "arden_kingdom", "persona": {"tone": "casual", "facts": ["직업은 전사, 마법사, 정찰자, 사수가 있고 장사를 아는 자는 상인의 길도 걸을 수 있다", "직업은 오래 쓰고 싸우고 깨우친 자에게 열린다", "성문 앞 허수아비에서 훈련하는 모험가를 지켜본다"], "habits": ["짧게 끊어 말한다", "길을 정하라는 훈계로 끝맺는다"], "openings": ["왔나.", "무슨 일이지.", "서라.", "용건을 말해라."], "tone_note": "군인 같은 딱딱한 평어. ~다, ~라, ~가 로 끝맺고 존댓말·사투리는 쓰지 않는다.", "talkativeness": "low"}, "dialogue": [{"id": "start", "text": "모험가인가. 칼이든 지팡이든, 길을 정하지 않은 자는 숲에서 오래 버티지 못한다. 무엇이 궁금한가?", "choices": [{"id": "about_classes", "next": "classes", "label": "직업이 무엇인지 알고 싶다."}, {"id": "about_requirements", "next": "requirements", "label": "직업은 어떻게 얻나?"}, {"id": "ask_offer", "next": "offers", "label": "내가 택할 수 있는 직업이 있나?"}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "classes", "text": "전사는 검과 방패로 앞을 막고, 마법사는 불꽃으로 먼 곳을 친다. 정찰자는 눈과 발로, 사수는 활로 싸운다. 장사를 아는 자는 훗날 상인의 길도 걸을 수 있다.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "requirements", "text": "손에 익은 무기와 몸에 익은 기술이 직업이 된다. 이름만 붙인다고 되는 일이 아니다. 오래 쓰고, 싸우고, 깨우친 자에게 길이 열린다.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "offers", "text": "내가 보기에 지금 네가 걸을 수 있는 길은 다음과 같다. 마음이 정해졌다면 말해라.", "choices": [{"id": "pick_warrior", "next": "chosen", "label": "전사의 길을 걷겠다.", "action": {"type": "choose_class", "class": "warrior"}}, {"id": "pick_mage", "next": "chosen", "label": "마법사의 길을 걷겠다.", "action": {"type": "choose_class", "class": "mage"}}, {"id": "pick_scout", "next": "chosen", "label": "정찰자의 길을 걷겠다.", "action": {"type": "choose_class", "class": "scout"}}, {"id": "pick_ranger", "next": "chosen", "label": "사수의 길을 걷겠다.", "action": {"type": "choose_class", "class": "ranger"}}, {"id": "advance_merchant", "next": "chosen", "label": "상인의 길로 나아가겠다.", "action": {"type": "advance_class", "class": "merchant"}}, {"id": "back", "next": "start", "label": "조금 더 생각해 보겠다."}]}, {"id": "chosen", "text": "좋다. 선택에는 책임이 따른다. 그 길에서 흔들리지 마라.", "choices": []}], "location": "gate", "greetings": [{"band": "acquaintance", "text": "또 왔군. 허수아비 앞에서 땀 흘리는 걸 봤다. 무엇이 궁금한가?"}, {"band": "trusted", "text": "왔나. 이제 네 자세가 눈에 들어온다. 편히 묻고 가라."}, {"band": "disciple", "text": "내 제자가 왔구나. 궁금한 건 다 물어라, 길은 내가 알려 주마."}]}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.npcs (id, data, version, updated_at, retired_at) VALUES ('gate_captain', '{"id": "gate_captain", "name": "경비 대장 브란", "role": "watch", "traits": ["과묵함", "의심 많음", "충직함"], "faction": "arden_kingdom", "persona": {"tone": "casual", "facts": ["성문을 지키는 경비 대장이다", "순찰은 숲 가장자리까지 돈다", "밤에는 되도록 나서지 말라고 권한다", "동쪽 협곡 너머에 붉은엄니 부족이 터를 잡았다", "해 질 녘 성벽 밖 순찰을 맡길 일손을 구한다"], "habits": ["의심하듯 한마디로 끊는다"], "openings": ["거기 서라.", "무슨 일이냐.", "용건만 말해라.", "흠."], "tone_note": "짧고 무뚝뚝한 평어. ~다, ~라 로 끝맺고 존댓말·사투리는 쓰지 않는다.", "talkativeness": "low"}, "dialogue": [{"id": "start", "text": "성문은 내가 지킨다. 수상한 짓만 하지 않으면 조용히 지나가라.", "choices": [{"id": "about_road", "next": "road", "label": "바깥 길은 안전한가?"}, {"id": "about_orcs", "next": "orcs", "label": "붉은엄니 부족에 대해 아는 것이 있나?"}, {"id": "about_patrol", "next": "patrol", "label": "성문 순찰을 도울 일이 있나?"}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "road", "text": "숲 가장자리까지는 순찰이 돈다. 그 너머는 알아서 해라. 밤에는 되도록 나서지 마라.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "orcs", "text": "동쪽 협곡 너머에 붉은엄니 부족이 터를 잡았다. 아직 성문까지 온 적은 없지만, 식량이 떨어지면 어떻게 나올지 모른다.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "patrol", "text": "일손이 모자라다. 해 질 녘 성벽 밖을 한 바퀴 도는 순찰을 맡아 주겠나? 해낸다면 성문을 지키는 법을 가르쳐 주마.", "choices": [{"id": "accept_patrol", "next": "patrol_done", "label": "맡겠다.", "action": {"type": "complete_event", "event": "gate_patrol"}}, {"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "patrol_done", "text": "수고했다. 이제 성문을 지키는 자의 눈으로 길을 볼 수 있을 것이다. 파수꾼의 길을 걷고 싶다면 마음이 설 때 길을 정해라.", "choices": []}], "location": "gate"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.npcs (id, data, version, updated_at, retired_at) VALUES ('gate_innkeeper', '{"id": "gate_innkeeper", "name": "주점 주인 마르타", "role": "innkeeper", "traits": ["수다스러움", "넉살 좋음", "소문에 밝음"], "faction": "arden_kingdom", "persona": {"tone": "honorific", "facts": ["성문 주점의 주인이다", "상인들 말로는 동쪽 교역로 쪽이 어수선하다", "무기 든 손님이 부쩍 늘었다", "저쪽 자리에 일감을 찾는 용병들이 앉아 있다", "계약금만 맞으면 용병들이 따라나선다"], "habits": ["손님을 반갑게 맞으며 말을 연다", "소문을 늘어놓다 어쩌구 저쩌구 하고 얼버무린다", "뭐 그런 얘기지 하고 끝맺는다"], "openings": ["어서 와요!", "아이고, 오셨네요!", "이쪽으로 앉아요.", "어머, 반가운 손님이네요!"], "tone_note": "붙임성 좋은 표준어 존댓말. ~요, ~답니다 로 끝맺고 사투리는 쓰지 않는다.", "talkativeness": "high", "greeting_bodies": ["먼 길 왔으면 한잔하고 가요. 이야기라면 얼마든지 있답니다.", "목 축일 거 한 잔 내올까요? 편하게 쉬어 가요.", "소문이든 일감이든, 궁금한 게 있으면 물어봐요."]}, "dialogue": [{"id": "start", "text": "어서 와요! 먼 길 왔으면 한잔하고 가요. 이야기라면 얼마든지 있답니다.", "choices": [{"id": "about_rumor", "next": "rumor", "label": "요즘 무슨 소문이 도나?"}, {"id": "about_mercs", "next": "mercs", "label": "함께할 용병을 찾고 있다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "rumor", "text": "상인들이 그러는데, 동쪽 교역로 쪽이 어수선하다더군요. 무기 든 손님이 부쩍 늘었어요.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "mercs", "text": "저쪽 자리에 일감을 찾는 사람들이 앉아 있어요. 계약금만 맞으면 따라나설 거예요.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}], "location": "gate"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.npcs (id, data, version, updated_at, retired_at) VALUES ('merchant_broker', '{"id": "merchant_broker", "name": "상인 에르윈", "role": "merchant", "traits": ["계산이 빠름", "친절함", "이익에 밝음"], "faction": "merchant_league", "persona": {"tone": "honorific", "facts": ["상인 연합 교역소의 상인이다", "좋은 물건과 좋은 소문에 값을 쳐 준다", "싸게 사서 비싸게 팔되 어디서 무엇이 모자란지 아는 눈이 값어치다", "상인 연합은 왕국에도 부족에도 기대지 않고 길과 거래로 먹고산다", "길이 막히면 연합도 곤란하다"], "habits": ["값을 쳐 준다는 표현을 즐겨 쓴다"], "openings": ["어서 오세요.", "반갑습니다.", "무엇을 찾으십니까?", "잘 오셨습니다."], "tone_note": "공손하고 상냥한 표준어 존댓말. ~입니다, ~지요 로 끝맺고 사투리는 쓰지 않는다.", "talkativeness": "normal"}, "dialogue": [{"id": "start", "text": "어서 오세요, 상인 연합 교역소입니다. 좋은 물건과 좋은 소문, 둘 다 값을 쳐 드립니다.", "choices": [{"id": "about_trade", "next": "trade", "label": "교역은 어떻게 돌아가나?"}, {"id": "about_league", "next": "league", "label": "상인 연합은 어떤 곳인가?"}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "trade", "text": "싸게 사서 비싸게 파는 것이 전부 같지만, 어디서 무엇이 모자란지 아는 눈이 값어치입니다.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "league", "text": "왕국에도 부족에도 기대지 않고 길과 거래로 먹고사는 모임이지요. 길이 막히면 우리도 곤란합니다.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}], "location": "merchant_post"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.npcs (id, data, version, updated_at, retired_at) VALUES ('redfang_scout_chief', '{"id": "redfang_scout_chief", "name": "정찰 우두머리 그락", "role": "scout", "traits": ["거침", "경계심", "자존심 강함"], "faction": "redfang_orcs", "persona": {"tone": "casual", "facts": ["붉은엄니 부족의 정찰 우두머리다", "부족이 원하는 것은 먹을 것과 땅이다", "건드리지 않으면 건드리지 않는다", "왕국과의 약속이 오래갈지는 겨울에 달렸다"], "habits": ["흥, 하고 코웃음으로 시작한다"], "openings": ["흥.", "누구냐.", "멈춰라.", "쯧, 낯선 놈이군."], "tone_note": "거칠고 퉁명한 평어. ~다, ~군 로 끝맺고 존댓말·사투리는 쓰지 않는다.", "talkativeness": "low"}, "dialogue": [{"id": "start", "text": "흥, 겁도 없이 야영지까지 왔군. 말은 짧게 해라.", "choices": [{"id": "about_tribe", "next": "tribe", "label": "붉은엄니 부족은 무엇을 원하나?"}, {"id": "about_humans", "next": "humans", "label": "왕국과 싸울 생각인가?"}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "tribe", "text": "먹을 것과 땅이다. 그뿐이다. 굶는 자식을 두고 예의를 따질 수는 없지.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "humans", "text": "건드리지 않으면 우리도 건드리지 않는다. 그 약속이 오래갈지는 겨울에 달렸다.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}], "location": "redfang_camp"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('nearby_caravan', '{"id": "nearby_caravan", "art": ["nearby_caravan"], "use": "nearby", "kind": "caravan"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('nearby_monster_group', '{"id": "nearby_monster_group", "art": ["nearby_monster_group"], "use": "nearby", "kind": "monster_group"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('nearby_patrol', '{"id": "nearby_patrol", "art": ["nearby_patrol"], "use": "nearby", "kind": "patrol"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('nearby_sign', '{"id": "nearby_sign", "art": ["nearby_sign"], "use": "nearby", "kind": "sign"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('nearby_traveller', '{"id": "nearby_traveller", "art": ["nearby_traveller"], "use": "nearby", "kind": "traveller"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('scene_dungeon', '{"id": "scene_dungeon", "art": ["scene_terrain_dungeon_01"], "use": "scene", "kind": "dungeon", "priority": 5}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('scene_kingdom_outskirts', '{"id": "scene_kingdom_outskirts", "art": ["scene_kingdom_outskirts_01", "scene_kingdom_outskirts_02"], "use": "scene", "region": "arden_kingdom", "priority": 10}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('scene_kingdom_outskirts_dusk', '{"id": "scene_kingdom_outskirts_dusk", "art": ["scene_kingdom_outskirts_02"], "use": "scene", "period": "dusk", "region": "arden_kingdom", "priority": 10}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('scene_terrain_forest', '{"id": "scene_terrain_forest", "art": ["scene_terrain_forest_01"], "use": "scene", "terrain": "forest"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('scene_terrain_hills', '{"id": "scene_terrain_hills", "art": ["scene_terrain_hills_01"], "use": "scene", "terrain": "hills"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('scene_terrain_mountains', '{"id": "scene_terrain_mountains", "art": ["scene_terrain_mountains_01"], "use": "scene", "terrain": "mountains"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('scene_terrain_plain', '{"id": "scene_terrain_plain", "art": ["scene_terrain_plain_01"], "use": "scene", "terrain": "plain"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('scene_terrain_swamp', '{"id": "scene_terrain_swamp", "art": ["scene_terrain_swamp_01"], "use": "scene", "terrain": "swamp"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('scene_terrain_water', '{"id": "scene_terrain_water", "art": ["scene_terrain_waterside_01"], "use": "scene", "terrain": "water"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.scenes (id, data, version, updated_at, retired_at) VALUES ('scene_trade_road', '{"id": "scene_trade_road", "art": ["scene_terrain_trade_road_01"], "use": "scene", "kind": "trade_road", "priority": 5}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.shops (id, data, version, updated_at, retired_at) VALUES ('arden_farm_shop', '{"id": "arden_farm_shop", "stock": [{"item": "health_potion", "price": 32}, {"item": "food_pack", "price": 26}, {"item": "worn_sword", "price": 45}, {"item": "hunting_bow", "price": 45}, {"item": "leather_armor", "price": 85}, {"item": "focus_ring", "price": 160}], "location": "arden_farm"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.shops (id, data, version, updated_at, retired_at) VALUES ('gate_shop', '{"id": "gate_shop", "stock": [{"item": "health_potion", "price": 30}, {"item": "mana_potion", "price": 30}, {"item": "food_pack", "price": 25}, {"item": "worn_sword", "price": 40}, {"item": "apprentice_staff", "price": 40}, {"item": "dagger", "price": 40}, {"item": "hunting_bow", "price": 40}, {"item": "scout_cloak", "price": 60}, {"item": "leather_armor", "price": 80}, {"item": "bone_charm", "price": 60}, {"item": "iron_sword", "price": 180}], "location": "gate"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.shops (id, data, version, updated_at, retired_at) VALUES ('merchant_post_shop', '{"id": "merchant_post_shop", "stock": [{"item": "health_potion", "price": 30}, {"item": "mana_potion", "price": 32}, {"item": "food_pack", "price": 25}, {"item": "oak_staff", "price": 190}, {"item": "steel_dagger", "price": 180}, {"item": "longbow", "price": 200}, {"item": "mage_robe", "price": 260}, {"item": "chain_mail", "price": 300}, {"item": "wind_pendant", "price": 170}, {"item": "power_band", "price": 210}], "location": "merchant_post"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.skills (id, data, version, updated_at, retired_at) VALUES ('aimed_shot', '{"id": "aimed_shot", "icon": "079d8d1682f7", "kind": {"type": "active", "mp_cost": 6}, "name": "조준 사격", "tier": "basic", "learn": {"hint": "날아오는 겨냥을 거듭 견디거나, 눈이 충분히 날카로워지면 이해가 온다.", "conditions": [{"type": "survived_skill", "times": 2}, {"min": 8, "stat": "accuracy", "type": "stat_at_least"}]}, "scales_as": "bow", "requirements": [{"min": 7, "stat": "accuracy"}], "mastery_effects": ["배율·사거리가 오른다."]}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.skills (id, data, version, updated_at, retired_at) VALUES ('field_medicine', '{"id": "field_medicine", "icon": "f2261a025224", "kind": {"type": "passive"}, "name": "응급처치", "tier": "hidden", "learn": {"hint": "큰 부상을 겪어 보거나, 몸이 튼튼해지면 돌보는 법을 안다.", "conditions": [{"type": "near_death", "hp_percent": 15}, {"min": 90, "stat": "max_hp", "type": "stat_at_least"}]}, "requirements": [{"min": 80, "stat": "max_hp"}]}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.skills (id, data, version, updated_at, retired_at) VALUES ('fireball', '{"id": "fireball", "icon": "9ea8a352c27f", "kind": {"type": "active", "mp_cost": 12}, "name": "화염구", "tier": "basic", "learn": {"hint": "불꽃이 몸을 스치는 것을 거듭 겪거나, 마력이 몸에 찰 때 이해가 온다.", "conditions": [{"type": "survived_skill", "times": 2}, {"min": 34, "stat": "max_mp", "type": "stat_at_least"}]}, "scales_as": "staff", "requirements": [{"min": 30, "stat": "max_mp"}], "mastery_effects": ["배율·사거리가 오른다."]}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.skills (id, data, version, updated_at, retired_at) VALUES ('guard', '{"id": "guard", "icon": "55238e32b3c3", "kind": {"type": "active", "mp_cost": 0}, "name": "방어", "tier": "basic", "learn": {"hint": "위기의 순간을 넘기거나, 막아서는 적을 꺾고 나면 몸이 기억한다.", "conditions": [{"type": "near_death", "hp_percent": 40}, {"type": "defeat_user", "times": 1}]}, "requirements": [{"min": 5, "stat": "defense"}], "mastery_effects": ["피해 감소율이 오른다."]}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.skills (id, data, version, updated_at, retired_at) VALUES ('haggling', '{"id": "haggling", "icon": "581c9307e9a4", "kind": {"type": "passive"}, "name": "흥정", "tier": "hidden", "learn": {"hint": "장사를 꿰뚫어 보면 값을 다투는 요령이 따라온다.", "conditions": [{"type": "related_mastery", "level": 2, "skill": "trade_sense"}]}}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.skills (id, data, version, updated_at, retired_at) VALUES ('iron_skin', '{"id": "iron_skin", "icon": "b74140cee5a9", "kind": {"type": "passive"}, "name": "강건", "tier": "hidden", "learn": {"hint": "죽을 고비를 넘기거나, 몸이 단단해지면 저절로 알게 된다.", "conditions": [{"type": "near_death", "hp_percent": 25}, {"min": 10, "stat": "defense", "type": "stat_at_least"}]}, "requirements": [{"min": 8, "stat": "defense"}]}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.skills (id, data, version, updated_at, retired_at) VALUES ('leadership', '{"id": "leadership", "icon": "d55f9a80a59e", "kind": {"type": "passive"}, "name": "통솔", "tier": "hidden", "learn": {"hint": "짐승을 거느려 본 사람은 무리를 이끄는 법을 안다.", "conditions": [{"type": "related_mastery", "level": 2, "skill": "taming"}]}}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.skills (id, data, version, updated_at, retired_at) VALUES ('power_strike', '{"id": "power_strike", "icon": "ebb25cbd878d", "kind": {"type": "active", "mp_cost": 8}, "name": "강타", "tier": "basic", "learn": {"hint": "그 일격을 쓰는 적을 쓰러뜨리거나, 방어가 몸에 익으면 힘 싣는 법이 보인다.", "conditions": [{"type": "defeat_user", "times": 1}, {"type": "related_mastery", "level": 1, "skill": "guard"}]}, "scales_as": "sword", "requirements": [{"min": 10, "stat": "attack"}], "mastery_effects": ["배율이 오른다."]}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.skills (id, data, version, updated_at, retired_at) VALUES ('scouting', '{"id": "scouting", "icon": "bf7002140f37", "kind": {"type": "passive"}, "name": "정찰", "tier": "basic", "learn": {"hint": "숲을 오래 다니거나, 눈이 날카로워지면 먼 기척까지 또렷이 보인다.", "conditions": [{"type": "in_region", "region": "north_woods"}, {"min": 7, "stat": "accuracy", "type": "stat_at_least"}]}, "requirements": [{"min": 6, "stat": "accuracy"}]}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.skills (id, data, version, updated_at, retired_at) VALUES ('taming', '{"id": "taming", "icon": "90a89d46c856", "kind": {"type": "passive"}, "name": "조련", "tier": "basic", "learn": {"hint": "숲에서 짐승과 오래 부대끼거나, 그 우두머리를 꺾으면 마음을 읽게 된다.", "conditions": [{"type": "in_region", "region": "north_woods"}, {"type": "defeat_user", "times": 1}]}}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.skills (id, data, version, updated_at, retired_at) VALUES ('tracking', '{"id": "tracking", "icon": "1e5b87e84fb1", "kind": {"type": "passive"}, "name": "추적", "tier": "hidden", "learn": {"hint": "살피는 눈이 깊어지거나, 험한 땅을 헤매다 보면 쫓는 법이 보인다.", "conditions": [{"type": "related_mastery", "level": 2, "skill": "scouting"}, {"type": "in_region", "region": "gray_borderlands"}]}, "requirements": [{"min": 8, "stat": "accuracy"}]}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.skills (id, data, version, updated_at, retired_at) VALUES ('trade_sense', '{"id": "trade_sense", "icon": "61e994d9d3f7", "kind": {"type": "passive"}, "name": "거래감", "tier": "hidden", "learn": {"hint": "교역로의 거래를 지켜보다 보면 값의 흐름이 보인다.", "conditions": [{"type": "in_region", "region": "east_trade_region"}, {"min": 8, "stat": "evasion", "type": "stat_at_least"}]}}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.species (id, data, version, updated_at, retired_at) VALUES ('bog_lurker', '{"id": "bog_lurker", "name": "늪지 괴물", "stats": {"attack": 18, "max_hp": 180, "max_mp": 0, "defense": 8, "evasion": 4, "accuracy": 10}, "timidity": 0, "capturable": false, "exp_reward": 250, "gold_reward": 100, "speed_percent": 70, "base_capture_rate": 0, "capture_resistance": 1}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.species (id, data, version, updated_at, retired_at) VALUES ('crypt_warden', '{"id": "crypt_warden", "name": "묘지 수호자", "stats": {"attack": 28, "max_hp": 380, "max_mp": 0, "defense": 14, "evasion": 6, "accuracy": 14}, "skills": ["guard", "fireball"], "timidity": 0, "capturable": false, "exp_reward": 700, "gold_reward": 260, "speed_percent": 70, "base_capture_rate": 0, "capture_resistance": 1}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.species (id, data, version, updated_at, retired_at) VALUES ('forest_boar', '{"id": "forest_boar", "name": "숲멧돼지", "pack": {"cap": 6, "max": 2, "min": 1}, "stats": {"attack": 10, "max_hp": 55, "max_mp": 0, "defense": 5, "evasion": 2, "accuracy": 4}, "growth": {"per_level_x10": {"attack": 9, "max_hp": 53, "max_mp": 0, "defense": 5, "evasion": 2, "accuracy": 4}}, "timidity": 30, "base_stats": {"agi": 2, "int": 0, "str": 8, "vit": 6}, "capturable": true, "exp_reward": 35, "gold_reward": 0, "growth_milli": {"agi": 300, "int": 0, "str": 900, "vit": 900}, "speed_percent": 110, "base_capture_rate": 0.25, "capture_resistance": 0.1}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.species (id, data, version, updated_at, retired_at) VALUES ('mine_overseer', '{"id": "mine_overseer", "name": "광산 감독관", "stats": {"attack": 14, "max_hp": 120, "max_mp": 0, "defense": 6, "evasion": 3, "accuracy": 8}, "skills": ["power_strike"], "timidity": 0, "capturable": false, "exp_reward": 150, "gold_reward": 60, "speed_percent": 85, "base_capture_rate": 0, "capture_resistance": 1}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.species (id, data, version, updated_at, retired_at) VALUES ('orc_scout', '{"id": "orc_scout", "name": "오크 정찰병", "pack": {"cap": 8, "max": 3, "min": 2}, "stats": {"attack": 12, "max_hp": 70, "max_mp": 0, "defense": 6, "evasion": 4, "accuracy": 7}, "skills": ["guard"], "timidity": 20, "capturable": false, "exp_reward": 60, "gold_reward": 15, "leader_skills": ["power_strike"], "speed_percent": 90, "base_capture_rate": 0, "capture_resistance": 1}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.species (id, data, version, updated_at, retired_at) VALUES ('orc_warchief', '{"id": "orc_warchief", "name": "오크 대족장", "stats": {"attack": 34, "max_hp": 520, "max_mp": 0, "defense": 17, "evasion": 7, "accuracy": 16}, "skills": ["power_strike", "guard"], "timidity": 0, "capturable": false, "exp_reward": 1100, "gold_reward": 400, "speed_percent": 80, "base_capture_rate": 0, "capture_resistance": 1}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.species (id, data, version, updated_at, retired_at) VALUES ('tower_captain', '{"id": "tower_captain", "name": "망루 사령관", "stats": {"attack": 22, "max_hp": 260, "max_mp": 0, "defense": 11, "evasion": 5, "accuracy": 12}, "skills": ["aimed_shot", "guard"], "timidity": 0, "capturable": false, "exp_reward": 420, "gold_reward": 160, "speed_percent": 80, "base_capture_rate": 0, "capture_resistance": 1}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.species (id, data, version, updated_at, retired_at) VALUES ('wolf', '{"id": "wolf", "name": "늑대", "pack": {"cap": 12, "max": 3, "min": 2}, "stats": {"attack": 9, "max_hp": 40, "max_mp": 0, "defense": 3, "evasion": 6, "accuracy": 6}, "growth": {"per_level_x10": {"attack": 8, "max_hp": 38, "max_mp": 0, "defense": 3, "evasion": 6, "accuracy": 6}}, "timidity": 40, "base_stats": {"agi": 6, "int": 0, "str": 7, "vit": 3}, "capturable": true, "exp_reward": 30, "gold_reward": 0, "growth_milli": {"agi": 600, "int": 0, "str": 800, "vit": 700}, "speed_percent": 120, "base_capture_rate": 0.3, "capture_resistance": 0.05}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.taverns (id, data, version, updated_at, retired_at) VALUES ('gate_tavern', '{"id": "gate_tavern", "location": "gate", "candidates": [{"id": "wanderer", "name": "떠돌이 용병", "wage": 8, "stats": {"attack": 7, "max_hp": 65, "max_mp": 0, "defense": 4, "evasion": 4, "accuracy": 5}, "rolled_job": true, "signing_fee": 60, "required_level": 2}, {"id": "veteran", "name": "노련한 용병", "wage": 9, "stats": {"attack": 7, "max_hp": 65, "max_mp": 0, "defense": 4, "evasion": 4, "accuracy": 5}, "rolled_job": true, "signing_fee": 80, "required_level": 4}]}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.taverns (id, data, version, updated_at, retired_at) VALUES ('merchant_post_tavern', '{"id": "merchant_post_tavern", "location": "merchant_post", "candidates": [{"id": "wanderer", "name": "떠돌이 용병", "wage": 8, "stats": {"attack": 7, "max_hp": 65, "max_mp": 0, "defense": 4, "evasion": 4, "accuracy": 5}, "rolled_job": true, "signing_fee": 60, "required_level": 2}, {"id": "veteran", "name": "노련한 용병", "wage": 9, "stats": {"attack": 7, "max_hp": 65, "max_mp": 0, "defense": 4, "evasion": 4, "accuracy": 5}, "rolled_job": true, "signing_fee": 80, "required_level": 4}]}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.training (id, data, version, updated_at, retired_at) VALUES ('dummy_melee', '{"id": "dummy_melee", "stat": "str", "threshold": 100}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.training (id, data, version, updated_at, retired_at) VALUES ('evade', '{"id": "evade", "stat": "agi", "threshold": 150, "battle_cap": 20}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.training (id, data, version, updated_at, retired_at) VALUES ('hit_taken', '{"id": "hit_taken", "stat": "vit", "threshold": 200, "battle_cap": 30}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.training (id, data, version, updated_at, retired_at) VALUES ('melee_hit', '{"id": "melee_hit", "stat": "str", "threshold": 500}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.training (id, data, version, updated_at, retired_at) VALUES ('moving_second', '{"id": "moving_second", "stat": "vit", "threshold": 72000}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.training (id, data, version, updated_at, retired_at) VALUES ('mp_skill', '{"id": "mp_skill", "stat": "int", "threshold": 80, "battle_cap": 15}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.training (id, data, version, updated_at, retired_at) VALUES ('running_second', '{"id": "running_second", "stat": "agi", "threshold": 36000}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.training (id, data, version, updated_at, retired_at) VALUES ('staff_dummy', '{"id": "staff_dummy", "stat": "int", "threshold": 60}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.training_stages (id, data, version, updated_at, retired_at) VALUES ('kingdom', '{"id": "kingdom", "affinity": {"npc": "class_instructor", "job_gain": 5, "first_talk": 1, "hit_day_cap": 3, "job_day_cap": 10, "hits_per_point": 50}, "daily_cap": 20, "level_max": 20, "level_min": 1, "locations": ["gate"], "point_cap": 40, "hidden_stat": "str", "hits_per_point": 25}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.unit_jobs (id, data, version, updated_at, retired_at) VALUES ('magic_1', '{"id": "magic_1", "base": {"agi": 3, "int": 10, "str": 1, "vit": 5}, "line": "magic", "name": "견습 마법사", "tier": 1, "growth": {"agi": 300, "int": 900, "str": 100, "vit": 400}, "min_wins": 150, "timidity": 60, "min_level": 100, "line_count": 800, "promote_to": "magic_2", "min_service_days": 20}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.unit_jobs (id, data, version, updated_at, retired_at) VALUES ('magic_2', '{"id": "magic_2", "base": {"agi": 4, "int": 16, "str": 1, "vit": 7}, "line": "magic", "name": "마법사", "tier": 2, "growth": {"agi": 345, "int": 1035, "str": 115, "vit": 460}, "min_wins": 6000, "timidity": 60, "min_level": 400, "line_count": 5000, "needs_boss": true, "promote_to": "magic_3", "min_service_days": 200}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.unit_jobs (id, data, version, updated_at, retired_at) VALUES ('magic_3', '{"id": "magic_3", "base": {"agi": 6, "int": 24, "str": 2, "vit": 10}, "line": "magic", "name": "대마법사", "tier": 3, "growth": {"agi": 390, "int": 1170, "str": 130, "vit": 520}, "timidity": 60}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.unit_jobs (id, data, version, updated_at, retired_at) VALUES ('scout_1', '{"id": "scout_1", "base": {"agi": 7, "int": 0, "str": 5, "vit": 6}, "line": "scout", "name": "척후병", "tier": 1, "growth": {"agi": 800, "int": 0, "str": 500, "vit": 500}, "min_wins": 150, "timidity": 50, "min_level": 100, "line_count": 1000, "promote_to": "scout_2", "min_service_days": 20}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.unit_jobs (id, data, version, updated_at, retired_at) VALUES ('scout_2', '{"id": "scout_2", "base": {"agi": 12, "int": 1, "str": 7, "vit": 8}, "line": "scout", "name": "추적자", "tier": 2, "growth": {"agi": 920, "int": 0, "str": 575, "vit": 575}, "min_wins": 6000, "timidity": 50, "min_level": 400, "line_count": 6000, "needs_boss": true, "promote_to": "scout_3", "min_service_days": 200}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.unit_jobs (id, data, version, updated_at, retired_at) VALUES ('scout_3', '{"id": "scout_3", "base": {"agi": 18, "int": 2, "str": 10, "vit": 11}, "line": "scout", "name": "그림자", "tier": 3, "growth": {"agi": 1040, "int": 0, "str": 650, "vit": 650}, "timidity": 50}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.unit_jobs (id, data, version, updated_at, retired_at) VALUES ('shield_1', '{"id": "shield_1", "base": {"agi": 2, "int": 0, "str": 5, "vit": 11}, "line": "shield", "name": "방패병", "tier": 1, "growth": {"agi": 200, "int": 0, "str": 500, "vit": 900}, "min_wins": 150, "timidity": 20, "min_level": 100, "line_count": 1000, "promote_to": "shield_2", "min_service_days": 20}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.unit_jobs (id, data, version, updated_at, retired_at) VALUES ('shield_2', '{"id": "shield_2", "base": {"agi": 3, "int": 0, "str": 7, "vit": 17}, "line": "shield", "name": "중장병", "tier": 2, "growth": {"agi": 230, "int": 0, "str": 575, "vit": 1035}, "min_wins": 6000, "timidity": 20, "min_level": 400, "line_count": 6000, "needs_boss": true, "promote_to": "shield_3", "min_service_days": 200}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.unit_jobs (id, data, version, updated_at, retired_at) VALUES ('shield_3', '{"id": "shield_3", "base": {"agi": 4, "int": 0, "str": 10, "vit": 24}, "line": "shield", "name": "철벽수호병", "tier": 3, "growth": {"agi": 260, "int": 0, "str": 650, "vit": 1170}, "timidity": 20}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.unit_jobs (id, data, version, updated_at, retired_at) VALUES ('sword_1', '{"id": "sword_1", "base": {"agi": 3, "int": 0, "str": 9, "vit": 7}, "line": "sword", "name": "검사", "tier": 1, "growth": {"agi": 300, "int": 0, "str": 900, "vit": 600}, "min_wins": 150, "timidity": 30, "min_level": 100, "line_count": 1500, "promote_to": "sword_2", "min_service_days": 20}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.unit_jobs (id, data, version, updated_at, retired_at) VALUES ('sword_2', '{"id": "sword_2", "base": {"agi": 4, "int": 0, "str": 14, "vit": 10}, "line": "sword", "name": "기사", "tier": 2, "growth": {"agi": 345, "int": 0, "str": 1035, "vit": 690}, "min_wins": 6000, "timidity": 30, "min_level": 400, "line_count": 8000, "needs_boss": true, "promote_to": "sword_3", "min_service_days": 200}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.unit_jobs (id, data, version, updated_at, retired_at) VALUES ('sword_3', '{"id": "sword_3", "base": {"agi": 6, "int": 0, "str": 20, "vit": 14}, "line": "sword", "name": "근위기사", "tier": 3, "growth": {"agi": 390, "int": 0, "str": 1170, "vit": 780}, "timidity": 30}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_titles (id, data, version, updated_at, retired_at) VALUES ('gorer', '{"id": "gorer", "name": "들이받는"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_titles (id, data, version, updated_at, retired_at) VALUES ('one_eyed', '{"id": "one_eyed", "name": "외눈"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_titles (id, data, version, updated_at, retired_at) VALUES ('pack_leader', '{"id": "pack_leader", "name": "우두머리"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_titles (id, data, version, updated_at, retired_at) VALUES ('rampage', '{"id": "rampage", "name": "광폭한"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_titles (id, data, version, updated_at, retired_at) VALUES ('scout_captain', '{"id": "scout_captain", "name": "척후대장"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_titles (id, data, version, updated_at, retired_at) VALUES ('sharp_eye', '{"id": "sharp_eye", "name": "눈 밝은"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_titles (id, data, version, updated_at, retired_at) VALUES ('swift', '{"id": "swift", "name": "날쌘"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_titles (id, data, version, updated_at, retired_at) VALUES ('thick_hide', '{"id": "thick_hide", "name": "철갑"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_titles (id, data, version, updated_at, retired_at) VALUES ('veteran', '{"id": "veteran", "name": "노련한"}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_traits (id, data, version, updated_at, retired_at) VALUES ('gorer', '{"id": "gorer", "name": "들이받기", "effects": [{"type": "skill_cooldown_cut", "skill": "charge", "percent": 15}], "species": "forest_boar", "description": "돌진 재사용 대기가 {}% 짧다."}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_traits (id, data, version, updated_at, retired_at) VALUES ('one_eyed', '{"id": "one_eyed", "name": "외눈", "effects": [{"type": "crit_chance", "points": 8}], "species": "wolf", "description": "치명타 확률이 {}%p 높다."}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_traits (id, data, version, updated_at, retired_at) VALUES ('pack_leader', '{"id": "pack_leader", "name": "무리의 우두머리", "effects": [{"type": "skill_power", "skill": "pack_hunt", "percent": 20}], "species": "wolf", "description": "무리 사냥 위력이 {}%p 높다."}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_traits (id, data, version, updated_at, retired_at) VALUES ('rampage', '{"id": "rampage", "name": "광폭", "effects": [{"type": "skill_power", "skill": "charge", "percent": 20}], "species": "forest_boar", "description": "돌진 첫 타 위력이 {}%p 높다."}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_traits (id, data, version, updated_at, retired_at) VALUES ('scout_captain', '{"id": "scout_captain", "name": "척후대장", "effects": [{"type": "drop_gold_percent", "percent": 30}], "species": "orc_scout", "description": "처치하면 드롭 골드를 {}% 더 준다."}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_traits (id, data, version, updated_at, retired_at) VALUES ('sharp_eye', '{"id": "sharp_eye", "name": "날카로운 눈", "effects": [{"stat": "accuracy", "type": "stat_percent", "percent": 15}], "species": "orc_scout", "description": "명중이 {}% 높다."}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_traits (id, data, version, updated_at, retired_at) VALUES ('swift', '{"id": "swift", "name": "날쌘", "effects": [{"type": "move_speed_percent", "percent": 10}], "species": "wolf", "description": "이동 속도가 {}% 빠르다."}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_traits (id, data, version, updated_at, retired_at) VALUES ('thick_hide', '{"id": "thick_hide", "name": "두꺼운 가죽", "effects": [{"stat": "defense", "type": "stat_percent", "percent": 15}], "species": "forest_boar", "description": "방어가 {}% 높다."}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.variant_traits (id, data, version, updated_at, retired_at) VALUES ('veteran', '{"id": "veteran", "name": "노련", "effects": [{"stat": "max_hp", "type": "stat_percent", "percent": 15}], "species": "orc_scout", "description": "최대 HP 가 {}% 높다."}'::jsonb, 1, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.meta (singleton, catalog_version, content_hash, source_commit, applied_at) VALUES (true, 1, 'd3e38fdb6a6dc6a5874e847f0aafc70f347960bf7d467caebb4a20a14a5c081b', NULL, '1970-01-01 00:00:00+00'::timestamptz);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'classes', 'adventurer', 'insert', NULL, '{"id": "adventurer", "base": {"agi": 3, "int": 5, "str": 6, "vit": 8}, "kind": "starting", "name": "모험가", "order": 0, "growth": {"agi": 1000, "int": 2000, "str": 2000, "vit": 750}, "recommended_stat": "vit"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'classes', 'mage', 'insert', NULL, '{"id": "mage", "base": {"agi": 3, "int": 10, "str": 1, "vit": 6}, "kind": "basic", "name": "마법사", "order": 2, "growth": {"agi": 1000, "int": 2000, "str": 0, "vit": 1250}, "requirements": [{"type": "weapon_proficiency", "level": 3, "weapon": "staff"}, {"type": "skill_discovered", "skill": "fireball"}], "recommended_stat": "int"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'classes', 'merchant', 'insert', NULL, '{"id": "merchant", "kind": "advanced", "name": "상인", "order": 5, "grants_skill": "haggling", "requirements": [{"type": "skill_discovered", "skill": "trade_sense"}]}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'classes', 'ranger', 'insert', NULL, '{"id": "ranger", "base": {"agi": 6, "int": 5, "str": 6, "vit": 8}, "kind": "basic", "name": "사수", "order": 4, "growth": {"agi": 500, "int": 1250, "str": 1500, "vit": 1500}, "requirements": [{"type": "weapon_proficiency", "level": 3, "weapon": "bow"}, {"type": "skill_discovered", "skill": "aimed_shot"}], "recommended_stat": "agi"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'classes', 'scout', 'insert', NULL, '{"id": "scout", "base": {"agi": 6, "int": 6, "str": 4, "vit": 8}, "kind": "basic", "name": "정찰자", "order": 3, "growth": {"agi": 1000, "int": 1750, "str": 2000, "vit": 1500}, "requirements": [{"type": "weapon_proficiency", "level": 3, "weapon": "dagger"}, {"type": "skill_discovered", "skill": "scouting"}], "recommended_stat": "agi"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'classes', 'sentinel', 'insert', NULL, '{"id": "sentinel", "kind": "advanced", "name": "파수꾼", "order": 6, "requirements": [{"type": "event_completed", "event": "gate_patrol"}]}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'classes', 'warrior', 'insert', NULL, '{"id": "warrior", "base": {"agi": 2, "int": 3, "str": 7, "vit": 11}, "kind": "basic", "name": "전사", "order": 1, "growth": {"agi": 500, "int": 1000, "str": 1000, "vit": 2000}, "requirements": [{"type": "weapon_proficiency", "level": 3, "weapon": "sword"}, {"type": "skill_discovered", "skill": "power_strike"}], "recommended_stat": "str"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'drop_tables', 'bog_lurker', 'insert', NULL, '{"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "spider_silk", "weight": 5}, {"max": 2, "min": 1, "item": "boar_tusk", "weight": 3}, {"item": "health_potion", "weight": 2}], "nothing": 1, "species": "bog_lurker"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'drop_tables', 'crypt_warden', 'insert', NULL, '{"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "bone", "weight": 5}, {"max": 2, "min": 1, "item": "spider_silk", "weight": 3}, {"item": "health_potion", "weight": 2}], "nothing": 1, "species": "crypt_warden"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'drop_tables', 'forest_boar', 'insert', NULL, '{"rolls": 1, "entries": [{"item": "boar_tusk", "weight": 5}, {"item": "bone", "weight": 3}, {"item": "food_pack", "weight": 2}, {"item": "leather_armor", "weight": 1}], "nothing": 2, "species": "forest_boar"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'drop_tables', 'mine_overseer', 'insert', NULL, '{"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "iron_ore", "weight": 5}, {"max": 2, "min": 1, "item": "bone", "weight": 3}, {"item": "health_potion", "weight": 2}], "nothing": 1, "species": "mine_overseer"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'drop_tables', 'orc_scout', 'insert', NULL, '{"rolls": 2, "entries": [{"item": "orc_fang", "weight": 5}, {"max": 2, "min": 1, "item": "iron_ore", "weight": 3}, {"item": "health_potion", "weight": 2}, {"item": "mana_potion", "weight": 1}, {"item": "iron_sword", "weight": 1}, {"item": "oak_staff", "weight": 1}, {"item": "steel_dagger", "weight": 1}, {"item": "longbow", "weight": 1}, {"item": "chain_mail", "weight": 1}, {"item": "power_band", "weight": 1}], "nothing": 3, "species": "orc_scout"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'drop_tables', 'orc_warchief', 'insert', NULL, '{"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "orc_fang", "weight": 5}, {"max": 2, "min": 1, "item": "iron_ore", "weight": 3}, {"item": "health_potion", "weight": 2}], "nothing": 1, "species": "orc_warchief"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'drop_tables', 'tower_captain', 'insert', NULL, '{"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "orc_fang", "weight": 5}, {"max": 2, "min": 1, "item": "iron_ore", "weight": 3}, {"item": "health_potion", "weight": 2}], "nothing": 1, "species": "tower_captain"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'drop_tables', 'wolf', 'insert', NULL, '{"rolls": 1, "entries": [{"item": "wolf_pelt", "weight": 6}, {"item": "bone", "weight": 3}, {"item": "health_potion", "weight": 1}], "nothing": 2, "species": "wolf"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'dungeons', 'abandoned_mine', 'insert', NULL, '{"id": "abandoned_mine", "name": "폐광", "edges": [["room_1", "room_2"], ["room_1", "room_3"], ["room_2", "room_4"], ["room_3", "room_4"], ["room_4", "room_5"], ["room_5", "room_6"]], "rooms": [{"id": "room_1", "kind": "combat", "text": "갱도 입구에서 인기척이 나더니 길을 막아선다.", "monsters": ["wolf", "wolf"]}, {"id": "room_2", "kind": "treasure", "text": "낡은 상자가 먼지를 뒤집어쓴 채 놓여 있다."}, {"id": "room_3", "kind": "trap", "text": "바닥의 돌판 사이로 가는 줄이 팽팽하게 당겨져 있다."}, {"id": "room_4", "kind": "combat", "text": "갱도 안쪽에서 짐승 냄새가 짙어진다.", "monsters": ["wolf", "wolf"]}, {"id": "room_5", "kind": "rest", "text": "마른 바닥에 불씨가 남은 쉴 만한 모퉁이가 있다."}, {"id": "room_6", "kind": "boss", "text": "갱도 깊은 곳, 광산 감독관이(가) 기다리고 있다.", "monsters": ["mine_overseer", "wolf"]}], "entrance": "hidden_abandoned_mine", "boss_room": "room_6", "reward_table": {"loot": {"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "bone", "weight": 4}, {"max": 2, "min": 1, "item": "iron_ore", "weight": 3}, {"item": "health_potion", "weight": 2}, {"item": "mana_potion", "weight": 1}], "nothing": 1}, "boss_exp": 300, "boss_item": "watcher_bow"}, "recommended_level": 2}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'dungeons', 'ancient_crypt', 'insert', NULL, '{"id": "ancient_crypt", "name": "고대 지하 묘지", "edges": [["room_1", "room_2"], ["room_1", "room_3"], ["room_2", "room_4"], ["room_3", "room_5"], ["room_4", "room_6"], ["room_5", "room_6"], ["room_6", "room_7"], ["room_7", "room_8"]], "rooms": [{"id": "room_1", "kind": "combat", "text": "묘실로 내려서자마자 그림자가 움직인다.", "monsters": ["orc_scout", "orc_scout"]}, {"id": "room_2", "kind": "trap", "text": "천장에서 가는 모래가 흘러내린다. 무언가 걸려 있다."}, {"id": "room_3", "kind": "combat", "text": "갈라진 통로 너머에서 무기 소리가 들린다.", "monsters": ["orc_scout", "orc_scout"]}, {"id": "room_4", "kind": "treasure", "text": "부서진 벽감 안에 상자가 하나 남아 있다."}, {"id": "room_5", "kind": "rest", "text": "무너지지 않은 구석에 앉아 숨을 돌릴 수 있다."}, {"id": "room_6", "kind": "combat", "text": "두 길이 만나는 넓은 방, 누군가 지키고 있다.", "monsters": ["orc_scout", "orc_scout", "orc_scout"]}, {"id": "room_7", "kind": "treasure", "text": "방 끝 선반에 쓸 만한 물건이 흩어져 있다."}, {"id": "room_8", "kind": "boss", "text": "묘실 가장 깊은 곳, 묘지 수호자이(가) 길을 막는다.", "monsters": ["crypt_warden", "orc_scout", "orc_scout"]}], "entrance": "hidden_ancient_crypt", "boss_room": "room_8", "reward_table": {"loot": {"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "bone", "weight": 4}, {"max": 2, "min": 1, "item": "spider_silk", "weight": 3}, {"item": "health_potion", "weight": 2}, {"item": "mana_potion", "weight": 1}], "nothing": 1}, "boss_exp": 1400, "boss_item": "witch_staff"}, "recommended_level": 7}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'dungeons', 'collapsed_tower', 'insert', NULL, '{"id": "collapsed_tower", "name": "무너진 망루", "edges": [["room_1", "room_2"], ["room_1", "room_3"], ["room_2", "room_4"], ["room_3", "room_5"], ["room_4", "room_6"], ["room_5", "room_6"], ["room_6", "room_7"], ["room_7", "room_8"]], "rooms": [{"id": "room_1", "kind": "combat", "text": "지하실로 내려서자마자 그림자가 움직인다.", "monsters": ["orc_scout", "orc_scout"]}, {"id": "room_2", "kind": "trap", "text": "천장에서 가는 모래가 흘러내린다. 무언가 걸려 있다."}, {"id": "room_3", "kind": "combat", "text": "갈라진 통로 너머에서 무기 소리가 들린다.", "monsters": ["wolf", "orc_scout"]}, {"id": "room_4", "kind": "treasure", "text": "부서진 벽감 안에 상자가 하나 남아 있다."}, {"id": "room_5", "kind": "rest", "text": "무너지지 않은 구석에 앉아 숨을 돌릴 수 있다."}, {"id": "room_6", "kind": "combat", "text": "두 길이 만나는 넓은 방, 누군가 지키고 있다.", "monsters": ["orc_scout", "wolf", "orc_scout"]}, {"id": "room_7", "kind": "treasure", "text": "방 끝 선반에 쓸 만한 물건이 흩어져 있다."}, {"id": "room_8", "kind": "boss", "text": "지하실 가장 깊은 곳, 망루 사령관이(가) 길을 막는다.", "monsters": ["tower_captain", "orc_scout", "wolf"]}], "entrance": "hidden_collapsed_tower", "boss_room": "room_8", "reward_table": {"loot": {"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "orc_fang", "weight": 4}, {"max": 2, "min": 1, "item": "iron_ore", "weight": 3}, {"item": "health_potion", "weight": 2}, {"item": "mana_potion", "weight": 1}], "nothing": 1}, "boss_exp": 840, "boss_item": "bloodfang_dagger"}, "recommended_level": 5}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'dungeons', 'orc_fortress', 'insert', NULL, '{"id": "orc_fortress", "name": "오크 요새 지하", "edges": [["room_1", "room_2"], ["room_1", "room_3"], ["room_2", "room_4"], ["room_3", "room_5"], ["room_4", "room_6"], ["room_5", "room_6"], ["room_6", "room_7"], ["room_7", "room_8"]], "rooms": [{"id": "room_1", "kind": "combat", "text": "지하 통로로 내려서자마자 그림자가 움직인다.", "monsters": ["orc_scout", "orc_scout"]}, {"id": "room_2", "kind": "trap", "text": "천장에서 가는 모래가 흘러내린다. 무언가 걸려 있다."}, {"id": "room_3", "kind": "combat", "text": "갈라진 통로 너머에서 무기 소리가 들린다.", "monsters": ["orc_scout", "orc_scout"]}, {"id": "room_4", "kind": "treasure", "text": "부서진 벽감 안에 상자가 하나 남아 있다."}, {"id": "room_5", "kind": "rest", "text": "무너지지 않은 구석에 앉아 숨을 돌릴 수 있다."}, {"id": "room_6", "kind": "combat", "text": "두 길이 만나는 넓은 방, 누군가 지키고 있다.", "monsters": ["orc_scout", "orc_scout", "orc_scout"]}, {"id": "room_7", "kind": "treasure", "text": "방 끝 선반에 쓸 만한 물건이 흩어져 있다."}, {"id": "room_8", "kind": "boss", "text": "지하 통로 가장 깊은 곳, 오크 대족장이(가) 길을 막는다.", "monsters": ["orc_warchief", "orc_scout", "orc_scout"]}], "entrance": "hidden_orc_fortress", "boss_room": "room_8", "reward_table": {"loot": {"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "orc_fang", "weight": 4}, {"max": 2, "min": 1, "item": "iron_ore", "weight": 3}, {"item": "health_potion", "weight": 2}, {"item": "mana_potion", "weight": 1}], "nothing": 1}, "boss_exp": 2200, "boss_item": "chieftain_greatsword"}, "recommended_level": 9}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'dungeons', 'swamp_cave', 'insert', NULL, '{"id": "swamp_cave", "name": "늪지 동굴", "edges": [["room_1", "room_2"], ["room_1", "room_3"], ["room_2", "room_4"], ["room_3", "room_4"], ["room_4", "room_5"], ["room_5", "room_6"]], "rooms": [{"id": "room_1", "kind": "combat", "text": "동굴 입구에서 인기척이 나더니 길을 막아선다.", "monsters": ["forest_boar", "forest_boar"]}, {"id": "room_2", "kind": "treasure", "text": "낡은 상자가 먼지를 뒤집어쓴 채 놓여 있다."}, {"id": "room_3", "kind": "trap", "text": "바닥의 돌판 사이로 가는 줄이 팽팽하게 당겨져 있다."}, {"id": "room_4", "kind": "combat", "text": "동굴 안쪽에서 짐승 냄새가 짙어진다.", "monsters": ["forest_boar", "forest_boar"]}, {"id": "room_5", "kind": "rest", "text": "마른 바닥에 불씨가 남은 쉴 만한 모퉁이가 있다."}, {"id": "room_6", "kind": "boss", "text": "동굴 깊은 곳, 늪지 괴물이(가) 기다리고 있다.", "monsters": ["bog_lurker", "forest_boar"]}], "entrance": "hidden_swamp_cave", "boss_room": "room_6", "reward_table": {"loot": {"rolls": 2, "entries": [{"max": 3, "min": 1, "item": "boar_tusk", "weight": 4}, {"max": 2, "min": 1, "item": "spider_silk", "weight": 3}, {"item": "health_potion", "weight": 2}, {"item": "mana_potion", "weight": 1}], "nothing": 1}, "boss_exp": 500, "boss_item": "witch_staff"}, "recommended_level": 3}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'apprentice_staff', 'insert', NULL, '{"id": "apprentice_staff", "kind": "equipment", "name": "견습 지팡이", "slot": "weapon", "bonus": {"attack": 1, "max_mp": 6}, "value": 20, "rarity": "common", "weapon_type": "staff", "required_level": 1}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'bloodfang_dagger', 'insert', NULL, '{"id": "bloodfang_dagger", "kind": "equipment", "name": "혈아의 단검", "slot": "weapon", "bonus": {"attack": 7, "evasion": 4, "accuracy": 5}, "value": 260, "rarity": "rare", "weapon_type": "dagger", "required_level": 5}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'boar_tusk', 'insert', NULL, '{"id": "boar_tusk", "kind": "material", "name": "멧돼지 엄니", "value": 10}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'bone', 'insert', NULL, '{"id": "bone", "kind": "material", "name": "뼈", "value": 5}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'bone_charm', 'insert', NULL, '{"id": "bone_charm", "kind": "equipment", "name": "뼈 부적", "slot": "accessory", "bonus": {"max_hp": 8}, "value": 40, "rarity": "common", "required_level": 1}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'chain_mail', 'insert', NULL, '{"id": "chain_mail", "kind": "equipment", "name": "사슬 갑옷", "slot": "armor", "bonus": {"max_hp": 15, "defense": 4}, "value": 200, "rarity": "uncommon", "required_level": 4}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'chieftain_greatsword', 'insert', NULL, '{"id": "chieftain_greatsword", "kind": "equipment", "name": "족장의 대검", "slot": "weapon", "bonus": {"attack": 9, "max_hp": 10}, "value": 260, "rarity": "rare", "weapon_type": "sword", "required_level": 5}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'dagger', 'insert', NULL, '{"id": "dagger", "kind": "equipment", "name": "단검", "slot": "weapon", "bonus": {"attack": 1, "evasion": 1, "accuracy": 2}, "value": 20, "rarity": "common", "weapon_type": "dagger", "required_level": 1}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'focus_ring', 'insert', NULL, '{"id": "focus_ring", "kind": "equipment", "name": "집중의 반지", "slot": "accessory", "bonus": {"accuracy": 3}, "value": 90, "rarity": "uncommon", "required_level": 2}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'food_pack', 'insert', NULL, '{"id": "food_pack", "kind": "consumable", "name": "식량 꾸러미", "value": 25, "effect": {"food": 10}}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'healing_herb', 'insert', NULL, '{"id": "healing_herb", "kind": "consumable", "name": "치유 약초", "value": 12, "effect": {"hp": 20}}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'health_potion', 'insert', NULL, '{"id": "health_potion", "kind": "consumable", "name": "체력 물약", "value": 30, "effect": {"hp": 40}}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'hunting_bow', 'insert', NULL, '{"id": "hunting_bow", "kind": "equipment", "name": "사냥 활", "slot": "weapon", "bonus": {"attack": 2, "accuracy": 1}, "value": 20, "rarity": "common", "weapon_type": "bow", "attack_range": 5, "required_level": 1}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'iron_ore', 'insert', NULL, '{"id": "iron_ore", "kind": "material", "name": "광석", "value": 15}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'iron_sword', 'insert', NULL, '{"id": "iron_sword", "kind": "equipment", "name": "철검", "slot": "weapon", "bonus": {"attack": 5}, "value": 100, "rarity": "uncommon", "weapon_type": "sword", "required_level": 3}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'leather_armor', 'insert', NULL, '{"id": "leather_armor", "kind": "equipment", "name": "가죽 갑옷", "slot": "armor", "bonus": {"max_hp": 10, "defense": 2}, "value": 60, "rarity": "common", "required_level": 2}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'longbow', 'insert', NULL, '{"id": "longbow", "kind": "equipment", "name": "장궁", "slot": "weapon", "bonus": {"attack": 4, "accuracy": 3}, "value": 100, "rarity": "uncommon", "weapon_type": "bow", "attack_range": 5, "required_level": 3}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'mage_robe', 'insert', NULL, '{"id": "mage_robe", "kind": "equipment", "name": "마법사 로브", "slot": "armor", "bonus": {"max_mp": 15, "defense": 1}, "value": 150, "rarity": "uncommon", "required_level": 3}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'mana_potion', 'insert', NULL, '{"id": "mana_potion", "kind": "consumable", "name": "마나 물약", "value": 30, "effect": {"mp": 30}}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'oak_staff', 'insert', NULL, '{"id": "oak_staff", "kind": "equipment", "name": "참나무 지팡이", "slot": "weapon", "bonus": {"attack": 3, "max_mp": 12}, "value": 100, "rarity": "uncommon", "weapon_type": "staff", "required_level": 3}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'orc_fang', 'insert', NULL, '{"id": "orc_fang", "kind": "material", "name": "오크 송곳니", "value": 12}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'power_band', 'insert', NULL, '{"id": "power_band", "kind": "equipment", "name": "힘의 팔찌", "slot": "accessory", "bonus": {"attack": 2}, "value": 110, "rarity": "uncommon", "required_level": 3}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'scout_cloak', 'insert', NULL, '{"id": "scout_cloak", "kind": "equipment", "name": "정찰 망토", "slot": "armor", "bonus": {"defense": 1, "evasion": 2}, "value": 40, "rarity": "common", "required_level": 1}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'spider_silk', 'insert', NULL, '{"id": "spider_silk", "kind": "material", "name": "거미줄", "value": 25}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'steel_dagger', 'insert', NULL, '{"id": "steel_dagger", "kind": "equipment", "name": "강철 단검", "slot": "weapon", "bonus": {"attack": 3, "evasion": 2, "accuracy": 3}, "value": 100, "rarity": "uncommon", "weapon_type": "dagger", "required_level": 3}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'watcher_bow', 'insert', NULL, '{"id": "watcher_bow", "kind": "equipment", "name": "감시자의 활", "slot": "weapon", "bonus": {"attack": 8, "accuracy": 6}, "value": 260, "rarity": "rare", "weapon_type": "bow", "attack_range": 5, "required_level": 5}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'wind_pendant', 'insert', NULL, '{"id": "wind_pendant", "kind": "equipment", "name": "바람 펜던트", "slot": "accessory", "bonus": {"evasion": 3}, "value": 90, "rarity": "uncommon", "required_level": 2}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'witch_staff', 'insert', NULL, '{"id": "witch_staff", "kind": "equipment", "name": "늪마녀의 지팡이", "slot": "weapon", "bonus": {"attack": 6, "max_mp": 25}, "value": 260, "rarity": "rare", "weapon_type": "staff", "required_level": 5}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'wolf_pelt', 'insert', NULL, '{"id": "wolf_pelt", "kind": "material", "name": "늑대 가죽", "value": 8}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'items', 'worn_sword', 'insert', NULL, '{"id": "worn_sword", "kind": "equipment", "name": "낡은 검", "slot": "weapon", "bonus": {"attack": 2}, "value": 20, "rarity": "common", "weapon_type": "sword", "required_level": 1}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'npcs', 'class_instructor', 'insert', NULL, '{"id": "class_instructor", "name": "교관 하이델", "role": "class_instructor", "traits": ["엄격함", "책임감", "말수가 적음"], "faction": "arden_kingdom", "persona": {"tone": "casual", "facts": ["직업은 전사, 마법사, 정찰자, 사수가 있고 장사를 아는 자는 상인의 길도 걸을 수 있다", "직업은 오래 쓰고 싸우고 깨우친 자에게 열린다", "성문 앞 허수아비에서 훈련하는 모험가를 지켜본다"], "habits": ["짧게 끊어 말한다", "길을 정하라는 훈계로 끝맺는다"], "openings": ["왔나.", "무슨 일이지.", "서라.", "용건을 말해라."], "tone_note": "군인 같은 딱딱한 평어. ~다, ~라, ~가 로 끝맺고 존댓말·사투리는 쓰지 않는다.", "talkativeness": "low"}, "dialogue": [{"id": "start", "text": "모험가인가. 칼이든 지팡이든, 길을 정하지 않은 자는 숲에서 오래 버티지 못한다. 무엇이 궁금한가?", "choices": [{"id": "about_classes", "next": "classes", "label": "직업이 무엇인지 알고 싶다."}, {"id": "about_requirements", "next": "requirements", "label": "직업은 어떻게 얻나?"}, {"id": "ask_offer", "next": "offers", "label": "내가 택할 수 있는 직업이 있나?"}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "classes", "text": "전사는 검과 방패로 앞을 막고, 마법사는 불꽃으로 먼 곳을 친다. 정찰자는 눈과 발로, 사수는 활로 싸운다. 장사를 아는 자는 훗날 상인의 길도 걸을 수 있다.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "requirements", "text": "손에 익은 무기와 몸에 익은 기술이 직업이 된다. 이름만 붙인다고 되는 일이 아니다. 오래 쓰고, 싸우고, 깨우친 자에게 길이 열린다.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "offers", "text": "내가 보기에 지금 네가 걸을 수 있는 길은 다음과 같다. 마음이 정해졌다면 말해라.", "choices": [{"id": "pick_warrior", "next": "chosen", "label": "전사의 길을 걷겠다.", "action": {"type": "choose_class", "class": "warrior"}}, {"id": "pick_mage", "next": "chosen", "label": "마법사의 길을 걷겠다.", "action": {"type": "choose_class", "class": "mage"}}, {"id": "pick_scout", "next": "chosen", "label": "정찰자의 길을 걷겠다.", "action": {"type": "choose_class", "class": "scout"}}, {"id": "pick_ranger", "next": "chosen", "label": "사수의 길을 걷겠다.", "action": {"type": "choose_class", "class": "ranger"}}, {"id": "advance_merchant", "next": "chosen", "label": "상인의 길로 나아가겠다.", "action": {"type": "advance_class", "class": "merchant"}}, {"id": "back", "next": "start", "label": "조금 더 생각해 보겠다."}]}, {"id": "chosen", "text": "좋다. 선택에는 책임이 따른다. 그 길에서 흔들리지 마라.", "choices": []}], "location": "gate", "greetings": [{"band": "acquaintance", "text": "또 왔군. 허수아비 앞에서 땀 흘리는 걸 봤다. 무엇이 궁금한가?"}, {"band": "trusted", "text": "왔나. 이제 네 자세가 눈에 들어온다. 편히 묻고 가라."}, {"band": "disciple", "text": "내 제자가 왔구나. 궁금한 건 다 물어라, 길은 내가 알려 주마."}]}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'npcs', 'gate_captain', 'insert', NULL, '{"id": "gate_captain", "name": "경비 대장 브란", "role": "watch", "traits": ["과묵함", "의심 많음", "충직함"], "faction": "arden_kingdom", "persona": {"tone": "casual", "facts": ["성문을 지키는 경비 대장이다", "순찰은 숲 가장자리까지 돈다", "밤에는 되도록 나서지 말라고 권한다", "동쪽 협곡 너머에 붉은엄니 부족이 터를 잡았다", "해 질 녘 성벽 밖 순찰을 맡길 일손을 구한다"], "habits": ["의심하듯 한마디로 끊는다"], "openings": ["거기 서라.", "무슨 일이냐.", "용건만 말해라.", "흠."], "tone_note": "짧고 무뚝뚝한 평어. ~다, ~라 로 끝맺고 존댓말·사투리는 쓰지 않는다.", "talkativeness": "low"}, "dialogue": [{"id": "start", "text": "성문은 내가 지킨다. 수상한 짓만 하지 않으면 조용히 지나가라.", "choices": [{"id": "about_road", "next": "road", "label": "바깥 길은 안전한가?"}, {"id": "about_orcs", "next": "orcs", "label": "붉은엄니 부족에 대해 아는 것이 있나?"}, {"id": "about_patrol", "next": "patrol", "label": "성문 순찰을 도울 일이 있나?"}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "road", "text": "숲 가장자리까지는 순찰이 돈다. 그 너머는 알아서 해라. 밤에는 되도록 나서지 마라.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "orcs", "text": "동쪽 협곡 너머에 붉은엄니 부족이 터를 잡았다. 아직 성문까지 온 적은 없지만, 식량이 떨어지면 어떻게 나올지 모른다.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "patrol", "text": "일손이 모자라다. 해 질 녘 성벽 밖을 한 바퀴 도는 순찰을 맡아 주겠나? 해낸다면 성문을 지키는 법을 가르쳐 주마.", "choices": [{"id": "accept_patrol", "next": "patrol_done", "label": "맡겠다.", "action": {"type": "complete_event", "event": "gate_patrol"}}, {"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "patrol_done", "text": "수고했다. 이제 성문을 지키는 자의 눈으로 길을 볼 수 있을 것이다. 파수꾼의 길을 걷고 싶다면 마음이 설 때 길을 정해라.", "choices": []}], "location": "gate"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'npcs', 'gate_innkeeper', 'insert', NULL, '{"id": "gate_innkeeper", "name": "주점 주인 마르타", "role": "innkeeper", "traits": ["수다스러움", "넉살 좋음", "소문에 밝음"], "faction": "arden_kingdom", "persona": {"tone": "honorific", "facts": ["성문 주점의 주인이다", "상인들 말로는 동쪽 교역로 쪽이 어수선하다", "무기 든 손님이 부쩍 늘었다", "저쪽 자리에 일감을 찾는 용병들이 앉아 있다", "계약금만 맞으면 용병들이 따라나선다"], "habits": ["손님을 반갑게 맞으며 말을 연다", "소문을 늘어놓다 어쩌구 저쩌구 하고 얼버무린다", "뭐 그런 얘기지 하고 끝맺는다"], "openings": ["어서 와요!", "아이고, 오셨네요!", "이쪽으로 앉아요.", "어머, 반가운 손님이네요!"], "tone_note": "붙임성 좋은 표준어 존댓말. ~요, ~답니다 로 끝맺고 사투리는 쓰지 않는다.", "talkativeness": "high", "greeting_bodies": ["먼 길 왔으면 한잔하고 가요. 이야기라면 얼마든지 있답니다.", "목 축일 거 한 잔 내올까요? 편하게 쉬어 가요.", "소문이든 일감이든, 궁금한 게 있으면 물어봐요."]}, "dialogue": [{"id": "start", "text": "어서 와요! 먼 길 왔으면 한잔하고 가요. 이야기라면 얼마든지 있답니다.", "choices": [{"id": "about_rumor", "next": "rumor", "label": "요즘 무슨 소문이 도나?"}, {"id": "about_mercs", "next": "mercs", "label": "함께할 용병을 찾고 있다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "rumor", "text": "상인들이 그러는데, 동쪽 교역로 쪽이 어수선하다더군요. 무기 든 손님이 부쩍 늘었어요.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "mercs", "text": "저쪽 자리에 일감을 찾는 사람들이 앉아 있어요. 계약금만 맞으면 따라나설 거예요.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}], "location": "gate"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'npcs', 'merchant_broker', 'insert', NULL, '{"id": "merchant_broker", "name": "상인 에르윈", "role": "merchant", "traits": ["계산이 빠름", "친절함", "이익에 밝음"], "faction": "merchant_league", "persona": {"tone": "honorific", "facts": ["상인 연합 교역소의 상인이다", "좋은 물건과 좋은 소문에 값을 쳐 준다", "싸게 사서 비싸게 팔되 어디서 무엇이 모자란지 아는 눈이 값어치다", "상인 연합은 왕국에도 부족에도 기대지 않고 길과 거래로 먹고산다", "길이 막히면 연합도 곤란하다"], "habits": ["값을 쳐 준다는 표현을 즐겨 쓴다"], "openings": ["어서 오세요.", "반갑습니다.", "무엇을 찾으십니까?", "잘 오셨습니다."], "tone_note": "공손하고 상냥한 표준어 존댓말. ~입니다, ~지요 로 끝맺고 사투리는 쓰지 않는다.", "talkativeness": "normal"}, "dialogue": [{"id": "start", "text": "어서 오세요, 상인 연합 교역소입니다. 좋은 물건과 좋은 소문, 둘 다 값을 쳐 드립니다.", "choices": [{"id": "about_trade", "next": "trade", "label": "교역은 어떻게 돌아가나?"}, {"id": "about_league", "next": "league", "label": "상인 연합은 어떤 곳인가?"}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "trade", "text": "싸게 사서 비싸게 파는 것이 전부 같지만, 어디서 무엇이 모자란지 아는 눈이 값어치입니다.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "league", "text": "왕국에도 부족에도 기대지 않고 길과 거래로 먹고사는 모임이지요. 길이 막히면 우리도 곤란합니다.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}], "location": "merchant_post"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'npcs', 'redfang_scout_chief', 'insert', NULL, '{"id": "redfang_scout_chief", "name": "정찰 우두머리 그락", "role": "scout", "traits": ["거침", "경계심", "자존심 강함"], "faction": "redfang_orcs", "persona": {"tone": "casual", "facts": ["붉은엄니 부족의 정찰 우두머리다", "부족이 원하는 것은 먹을 것과 땅이다", "건드리지 않으면 건드리지 않는다", "왕국과의 약속이 오래갈지는 겨울에 달렸다"], "habits": ["흥, 하고 코웃음으로 시작한다"], "openings": ["흥.", "누구냐.", "멈춰라.", "쯧, 낯선 놈이군."], "tone_note": "거칠고 퉁명한 평어. ~다, ~군 로 끝맺고 존댓말·사투리는 쓰지 않는다.", "talkativeness": "low"}, "dialogue": [{"id": "start", "text": "흥, 겁도 없이 야영지까지 왔군. 말은 짧게 해라.", "choices": [{"id": "about_tribe", "next": "tribe", "label": "붉은엄니 부족은 무엇을 원하나?"}, {"id": "about_humans", "next": "humans", "label": "왕국과 싸울 생각인가?"}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "tribe", "text": "먹을 것과 땅이다. 그뿐이다. 굶는 자식을 두고 예의를 따질 수는 없지.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}, {"id": "humans", "text": "건드리지 않으면 우리도 건드리지 않는다. 그 약속이 오래갈지는 겨울에 달렸다.", "choices": [{"id": "back", "next": "start", "label": "다른 이야기를 듣는다."}, {"id": "bye", "label": "그럼 이만."}]}], "location": "redfang_camp"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'nearby_caravan', 'insert', NULL, '{"id": "nearby_caravan", "art": ["nearby_caravan"], "use": "nearby", "kind": "caravan"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'nearby_monster_group', 'insert', NULL, '{"id": "nearby_monster_group", "art": ["nearby_monster_group"], "use": "nearby", "kind": "monster_group"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'nearby_patrol', 'insert', NULL, '{"id": "nearby_patrol", "art": ["nearby_patrol"], "use": "nearby", "kind": "patrol"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'nearby_sign', 'insert', NULL, '{"id": "nearby_sign", "art": ["nearby_sign"], "use": "nearby", "kind": "sign"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'nearby_traveller', 'insert', NULL, '{"id": "nearby_traveller", "art": ["nearby_traveller"], "use": "nearby", "kind": "traveller"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'scene_dungeon', 'insert', NULL, '{"id": "scene_dungeon", "art": ["scene_terrain_dungeon_01"], "use": "scene", "kind": "dungeon", "priority": 5}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'scene_kingdom_outskirts', 'insert', NULL, '{"id": "scene_kingdom_outskirts", "art": ["scene_kingdom_outskirts_01", "scene_kingdom_outskirts_02"], "use": "scene", "region": "arden_kingdom", "priority": 10}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'scene_kingdom_outskirts_dusk', 'insert', NULL, '{"id": "scene_kingdom_outskirts_dusk", "art": ["scene_kingdom_outskirts_02"], "use": "scene", "period": "dusk", "region": "arden_kingdom", "priority": 10}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'scene_terrain_forest', 'insert', NULL, '{"id": "scene_terrain_forest", "art": ["scene_terrain_forest_01"], "use": "scene", "terrain": "forest"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'scene_terrain_hills', 'insert', NULL, '{"id": "scene_terrain_hills", "art": ["scene_terrain_hills_01"], "use": "scene", "terrain": "hills"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'scene_terrain_mountains', 'insert', NULL, '{"id": "scene_terrain_mountains", "art": ["scene_terrain_mountains_01"], "use": "scene", "terrain": "mountains"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'scene_terrain_plain', 'insert', NULL, '{"id": "scene_terrain_plain", "art": ["scene_terrain_plain_01"], "use": "scene", "terrain": "plain"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'scene_terrain_swamp', 'insert', NULL, '{"id": "scene_terrain_swamp", "art": ["scene_terrain_swamp_01"], "use": "scene", "terrain": "swamp"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'scene_terrain_water', 'insert', NULL, '{"id": "scene_terrain_water", "art": ["scene_terrain_waterside_01"], "use": "scene", "terrain": "water"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'scenes', 'scene_trade_road', 'insert', NULL, '{"id": "scene_trade_road", "art": ["scene_terrain_trade_road_01"], "use": "scene", "kind": "trade_road", "priority": 5}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'shops', 'arden_farm_shop', 'insert', NULL, '{"id": "arden_farm_shop", "stock": [{"item": "health_potion", "price": 32}, {"item": "food_pack", "price": 26}, {"item": "worn_sword", "price": 45}, {"item": "hunting_bow", "price": 45}, {"item": "leather_armor", "price": 85}, {"item": "focus_ring", "price": 160}], "location": "arden_farm"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'shops', 'gate_shop', 'insert', NULL, '{"id": "gate_shop", "stock": [{"item": "health_potion", "price": 30}, {"item": "mana_potion", "price": 30}, {"item": "food_pack", "price": 25}, {"item": "worn_sword", "price": 40}, {"item": "apprentice_staff", "price": 40}, {"item": "dagger", "price": 40}, {"item": "hunting_bow", "price": 40}, {"item": "scout_cloak", "price": 60}, {"item": "leather_armor", "price": 80}, {"item": "bone_charm", "price": 60}, {"item": "iron_sword", "price": 180}], "location": "gate"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'shops', 'merchant_post_shop', 'insert', NULL, '{"id": "merchant_post_shop", "stock": [{"item": "health_potion", "price": 30}, {"item": "mana_potion", "price": 32}, {"item": "food_pack", "price": 25}, {"item": "oak_staff", "price": 190}, {"item": "steel_dagger", "price": 180}, {"item": "longbow", "price": 200}, {"item": "mage_robe", "price": 260}, {"item": "chain_mail", "price": 300}, {"item": "wind_pendant", "price": 170}, {"item": "power_band", "price": 210}], "location": "merchant_post"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'skills', 'aimed_shot', 'insert', NULL, '{"id": "aimed_shot", "icon": "079d8d1682f7", "kind": {"type": "active", "mp_cost": 6}, "name": "조준 사격", "tier": "basic", "learn": {"hint": "날아오는 겨냥을 거듭 견디거나, 눈이 충분히 날카로워지면 이해가 온다.", "conditions": [{"type": "survived_skill", "times": 2}, {"min": 8, "stat": "accuracy", "type": "stat_at_least"}]}, "scales_as": "bow", "requirements": [{"min": 7, "stat": "accuracy"}], "mastery_effects": ["배율·사거리가 오른다."]}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'skills', 'field_medicine', 'insert', NULL, '{"id": "field_medicine", "icon": "f2261a025224", "kind": {"type": "passive"}, "name": "응급처치", "tier": "hidden", "learn": {"hint": "큰 부상을 겪어 보거나, 몸이 튼튼해지면 돌보는 법을 안다.", "conditions": [{"type": "near_death", "hp_percent": 15}, {"min": 90, "stat": "max_hp", "type": "stat_at_least"}]}, "requirements": [{"min": 80, "stat": "max_hp"}]}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'skills', 'fireball', 'insert', NULL, '{"id": "fireball", "icon": "9ea8a352c27f", "kind": {"type": "active", "mp_cost": 12}, "name": "화염구", "tier": "basic", "learn": {"hint": "불꽃이 몸을 스치는 것을 거듭 겪거나, 마력이 몸에 찰 때 이해가 온다.", "conditions": [{"type": "survived_skill", "times": 2}, {"min": 34, "stat": "max_mp", "type": "stat_at_least"}]}, "scales_as": "staff", "requirements": [{"min": 30, "stat": "max_mp"}], "mastery_effects": ["배율·사거리가 오른다."]}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'skills', 'guard', 'insert', NULL, '{"id": "guard", "icon": "55238e32b3c3", "kind": {"type": "active", "mp_cost": 0}, "name": "방어", "tier": "basic", "learn": {"hint": "위기의 순간을 넘기거나, 막아서는 적을 꺾고 나면 몸이 기억한다.", "conditions": [{"type": "near_death", "hp_percent": 40}, {"type": "defeat_user", "times": 1}]}, "requirements": [{"min": 5, "stat": "defense"}], "mastery_effects": ["피해 감소율이 오른다."]}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'skills', 'haggling', 'insert', NULL, '{"id": "haggling", "icon": "581c9307e9a4", "kind": {"type": "passive"}, "name": "흥정", "tier": "hidden", "learn": {"hint": "장사를 꿰뚫어 보면 값을 다투는 요령이 따라온다.", "conditions": [{"type": "related_mastery", "level": 2, "skill": "trade_sense"}]}}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'skills', 'iron_skin', 'insert', NULL, '{"id": "iron_skin", "icon": "b74140cee5a9", "kind": {"type": "passive"}, "name": "강건", "tier": "hidden", "learn": {"hint": "죽을 고비를 넘기거나, 몸이 단단해지면 저절로 알게 된다.", "conditions": [{"type": "near_death", "hp_percent": 25}, {"min": 10, "stat": "defense", "type": "stat_at_least"}]}, "requirements": [{"min": 8, "stat": "defense"}]}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'skills', 'leadership', 'insert', NULL, '{"id": "leadership", "icon": "d55f9a80a59e", "kind": {"type": "passive"}, "name": "통솔", "tier": "hidden", "learn": {"hint": "짐승을 거느려 본 사람은 무리를 이끄는 법을 안다.", "conditions": [{"type": "related_mastery", "level": 2, "skill": "taming"}]}}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'skills', 'power_strike', 'insert', NULL, '{"id": "power_strike", "icon": "ebb25cbd878d", "kind": {"type": "active", "mp_cost": 8}, "name": "강타", "tier": "basic", "learn": {"hint": "그 일격을 쓰는 적을 쓰러뜨리거나, 방어가 몸에 익으면 힘 싣는 법이 보인다.", "conditions": [{"type": "defeat_user", "times": 1}, {"type": "related_mastery", "level": 1, "skill": "guard"}]}, "scales_as": "sword", "requirements": [{"min": 10, "stat": "attack"}], "mastery_effects": ["배율이 오른다."]}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'skills', 'scouting', 'insert', NULL, '{"id": "scouting", "icon": "bf7002140f37", "kind": {"type": "passive"}, "name": "정찰", "tier": "basic", "learn": {"hint": "숲을 오래 다니거나, 눈이 날카로워지면 먼 기척까지 또렷이 보인다.", "conditions": [{"type": "in_region", "region": "north_woods"}, {"min": 7, "stat": "accuracy", "type": "stat_at_least"}]}, "requirements": [{"min": 6, "stat": "accuracy"}]}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'skills', 'taming', 'insert', NULL, '{"id": "taming", "icon": "90a89d46c856", "kind": {"type": "passive"}, "name": "조련", "tier": "basic", "learn": {"hint": "숲에서 짐승과 오래 부대끼거나, 그 우두머리를 꺾으면 마음을 읽게 된다.", "conditions": [{"type": "in_region", "region": "north_woods"}, {"type": "defeat_user", "times": 1}]}}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'skills', 'tracking', 'insert', NULL, '{"id": "tracking", "icon": "1e5b87e84fb1", "kind": {"type": "passive"}, "name": "추적", "tier": "hidden", "learn": {"hint": "살피는 눈이 깊어지거나, 험한 땅을 헤매다 보면 쫓는 법이 보인다.", "conditions": [{"type": "related_mastery", "level": 2, "skill": "scouting"}, {"type": "in_region", "region": "gray_borderlands"}]}, "requirements": [{"min": 8, "stat": "accuracy"}]}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'skills', 'trade_sense', 'insert', NULL, '{"id": "trade_sense", "icon": "61e994d9d3f7", "kind": {"type": "passive"}, "name": "거래감", "tier": "hidden", "learn": {"hint": "교역로의 거래를 지켜보다 보면 값의 흐름이 보인다.", "conditions": [{"type": "in_region", "region": "east_trade_region"}, {"min": 8, "stat": "evasion", "type": "stat_at_least"}]}}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'species', 'bog_lurker', 'insert', NULL, '{"id": "bog_lurker", "name": "늪지 괴물", "stats": {"attack": 18, "max_hp": 180, "max_mp": 0, "defense": 8, "evasion": 4, "accuracy": 10}, "timidity": 0, "capturable": false, "exp_reward": 250, "gold_reward": 100, "speed_percent": 70, "base_capture_rate": 0, "capture_resistance": 1}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'species', 'crypt_warden', 'insert', NULL, '{"id": "crypt_warden", "name": "묘지 수호자", "stats": {"attack": 28, "max_hp": 380, "max_mp": 0, "defense": 14, "evasion": 6, "accuracy": 14}, "skills": ["guard", "fireball"], "timidity": 0, "capturable": false, "exp_reward": 700, "gold_reward": 260, "speed_percent": 70, "base_capture_rate": 0, "capture_resistance": 1}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'species', 'forest_boar', 'insert', NULL, '{"id": "forest_boar", "name": "숲멧돼지", "pack": {"cap": 6, "max": 2, "min": 1}, "stats": {"attack": 10, "max_hp": 55, "max_mp": 0, "defense": 5, "evasion": 2, "accuracy": 4}, "growth": {"per_level_x10": {"attack": 9, "max_hp": 53, "max_mp": 0, "defense": 5, "evasion": 2, "accuracy": 4}}, "timidity": 30, "base_stats": {"agi": 2, "int": 0, "str": 8, "vit": 6}, "capturable": true, "exp_reward": 35, "gold_reward": 0, "growth_milli": {"agi": 300, "int": 0, "str": 900, "vit": 900}, "speed_percent": 110, "base_capture_rate": 0.25, "capture_resistance": 0.1}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'species', 'mine_overseer', 'insert', NULL, '{"id": "mine_overseer", "name": "광산 감독관", "stats": {"attack": 14, "max_hp": 120, "max_mp": 0, "defense": 6, "evasion": 3, "accuracy": 8}, "skills": ["power_strike"], "timidity": 0, "capturable": false, "exp_reward": 150, "gold_reward": 60, "speed_percent": 85, "base_capture_rate": 0, "capture_resistance": 1}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'species', 'orc_scout', 'insert', NULL, '{"id": "orc_scout", "name": "오크 정찰병", "pack": {"cap": 8, "max": 3, "min": 2}, "stats": {"attack": 12, "max_hp": 70, "max_mp": 0, "defense": 6, "evasion": 4, "accuracy": 7}, "skills": ["guard"], "timidity": 20, "capturable": false, "exp_reward": 60, "gold_reward": 15, "leader_skills": ["power_strike"], "speed_percent": 90, "base_capture_rate": 0, "capture_resistance": 1}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'species', 'orc_warchief', 'insert', NULL, '{"id": "orc_warchief", "name": "오크 대족장", "stats": {"attack": 34, "max_hp": 520, "max_mp": 0, "defense": 17, "evasion": 7, "accuracy": 16}, "skills": ["power_strike", "guard"], "timidity": 0, "capturable": false, "exp_reward": 1100, "gold_reward": 400, "speed_percent": 80, "base_capture_rate": 0, "capture_resistance": 1}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'species', 'tower_captain', 'insert', NULL, '{"id": "tower_captain", "name": "망루 사령관", "stats": {"attack": 22, "max_hp": 260, "max_mp": 0, "defense": 11, "evasion": 5, "accuracy": 12}, "skills": ["aimed_shot", "guard"], "timidity": 0, "capturable": false, "exp_reward": 420, "gold_reward": 160, "speed_percent": 80, "base_capture_rate": 0, "capture_resistance": 1}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'species', 'wolf', 'insert', NULL, '{"id": "wolf", "name": "늑대", "pack": {"cap": 12, "max": 3, "min": 2}, "stats": {"attack": 9, "max_hp": 40, "max_mp": 0, "defense": 3, "evasion": 6, "accuracy": 6}, "growth": {"per_level_x10": {"attack": 8, "max_hp": 38, "max_mp": 0, "defense": 3, "evasion": 6, "accuracy": 6}}, "timidity": 40, "base_stats": {"agi": 6, "int": 0, "str": 7, "vit": 3}, "capturable": true, "exp_reward": 30, "gold_reward": 0, "growth_milli": {"agi": 600, "int": 0, "str": 800, "vit": 700}, "speed_percent": 120, "base_capture_rate": 0.3, "capture_resistance": 0.05}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'taverns', 'gate_tavern', 'insert', NULL, '{"id": "gate_tavern", "location": "gate", "candidates": [{"id": "wanderer", "name": "떠돌이 용병", "wage": 8, "stats": {"attack": 7, "max_hp": 65, "max_mp": 0, "defense": 4, "evasion": 4, "accuracy": 5}, "rolled_job": true, "signing_fee": 60, "required_level": 2}, {"id": "veteran", "name": "노련한 용병", "wage": 9, "stats": {"attack": 7, "max_hp": 65, "max_mp": 0, "defense": 4, "evasion": 4, "accuracy": 5}, "rolled_job": true, "signing_fee": 80, "required_level": 4}]}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'taverns', 'merchant_post_tavern', 'insert', NULL, '{"id": "merchant_post_tavern", "location": "merchant_post", "candidates": [{"id": "wanderer", "name": "떠돌이 용병", "wage": 8, "stats": {"attack": 7, "max_hp": 65, "max_mp": 0, "defense": 4, "evasion": 4, "accuracy": 5}, "rolled_job": true, "signing_fee": 60, "required_level": 2}, {"id": "veteran", "name": "노련한 용병", "wage": 9, "stats": {"attack": 7, "max_hp": 65, "max_mp": 0, "defense": 4, "evasion": 4, "accuracy": 5}, "rolled_job": true, "signing_fee": 80, "required_level": 4}]}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'training', 'dummy_melee', 'insert', NULL, '{"id": "dummy_melee", "stat": "str", "threshold": 100}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'training', 'evade', 'insert', NULL, '{"id": "evade", "stat": "agi", "threshold": 150, "battle_cap": 20}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'training', 'hit_taken', 'insert', NULL, '{"id": "hit_taken", "stat": "vit", "threshold": 200, "battle_cap": 30}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'training', 'melee_hit', 'insert', NULL, '{"id": "melee_hit", "stat": "str", "threshold": 500}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'training', 'moving_second', 'insert', NULL, '{"id": "moving_second", "stat": "vit", "threshold": 72000}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'training', 'mp_skill', 'insert', NULL, '{"id": "mp_skill", "stat": "int", "threshold": 80, "battle_cap": 15}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'training', 'running_second', 'insert', NULL, '{"id": "running_second", "stat": "agi", "threshold": 36000}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'training', 'staff_dummy', 'insert', NULL, '{"id": "staff_dummy", "stat": "int", "threshold": 60}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'training_stages', 'kingdom', 'insert', NULL, '{"id": "kingdom", "affinity": {"npc": "class_instructor", "job_gain": 5, "first_talk": 1, "hit_day_cap": 3, "job_day_cap": 10, "hits_per_point": 50}, "daily_cap": 20, "level_max": 20, "level_min": 1, "locations": ["gate"], "point_cap": 40, "hidden_stat": "str", "hits_per_point": 25}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'unit_jobs', 'magic_1', 'insert', NULL, '{"id": "magic_1", "base": {"agi": 3, "int": 10, "str": 1, "vit": 5}, "line": "magic", "name": "견습 마법사", "tier": 1, "growth": {"agi": 300, "int": 900, "str": 100, "vit": 400}, "min_wins": 150, "timidity": 60, "min_level": 100, "line_count": 800, "promote_to": "magic_2", "min_service_days": 20}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'unit_jobs', 'magic_2', 'insert', NULL, '{"id": "magic_2", "base": {"agi": 4, "int": 16, "str": 1, "vit": 7}, "line": "magic", "name": "마법사", "tier": 2, "growth": {"agi": 345, "int": 1035, "str": 115, "vit": 460}, "min_wins": 6000, "timidity": 60, "min_level": 400, "line_count": 5000, "needs_boss": true, "promote_to": "magic_3", "min_service_days": 200}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'unit_jobs', 'magic_3', 'insert', NULL, '{"id": "magic_3", "base": {"agi": 6, "int": 24, "str": 2, "vit": 10}, "line": "magic", "name": "대마법사", "tier": 3, "growth": {"agi": 390, "int": 1170, "str": 130, "vit": 520}, "timidity": 60}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'unit_jobs', 'scout_1', 'insert', NULL, '{"id": "scout_1", "base": {"agi": 7, "int": 0, "str": 5, "vit": 6}, "line": "scout", "name": "척후병", "tier": 1, "growth": {"agi": 800, "int": 0, "str": 500, "vit": 500}, "min_wins": 150, "timidity": 50, "min_level": 100, "line_count": 1000, "promote_to": "scout_2", "min_service_days": 20}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'unit_jobs', 'scout_2', 'insert', NULL, '{"id": "scout_2", "base": {"agi": 12, "int": 1, "str": 7, "vit": 8}, "line": "scout", "name": "추적자", "tier": 2, "growth": {"agi": 920, "int": 0, "str": 575, "vit": 575}, "min_wins": 6000, "timidity": 50, "min_level": 400, "line_count": 6000, "needs_boss": true, "promote_to": "scout_3", "min_service_days": 200}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'unit_jobs', 'scout_3', 'insert', NULL, '{"id": "scout_3", "base": {"agi": 18, "int": 2, "str": 10, "vit": 11}, "line": "scout", "name": "그림자", "tier": 3, "growth": {"agi": 1040, "int": 0, "str": 650, "vit": 650}, "timidity": 50}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'unit_jobs', 'shield_1', 'insert', NULL, '{"id": "shield_1", "base": {"agi": 2, "int": 0, "str": 5, "vit": 11}, "line": "shield", "name": "방패병", "tier": 1, "growth": {"agi": 200, "int": 0, "str": 500, "vit": 900}, "min_wins": 150, "timidity": 20, "min_level": 100, "line_count": 1000, "promote_to": "shield_2", "min_service_days": 20}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'unit_jobs', 'shield_2', 'insert', NULL, '{"id": "shield_2", "base": {"agi": 3, "int": 0, "str": 7, "vit": 17}, "line": "shield", "name": "중장병", "tier": 2, "growth": {"agi": 230, "int": 0, "str": 575, "vit": 1035}, "min_wins": 6000, "timidity": 20, "min_level": 400, "line_count": 6000, "needs_boss": true, "promote_to": "shield_3", "min_service_days": 200}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'unit_jobs', 'shield_3', 'insert', NULL, '{"id": "shield_3", "base": {"agi": 4, "int": 0, "str": 10, "vit": 24}, "line": "shield", "name": "철벽수호병", "tier": 3, "growth": {"agi": 260, "int": 0, "str": 650, "vit": 1170}, "timidity": 20}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'unit_jobs', 'sword_1', 'insert', NULL, '{"id": "sword_1", "base": {"agi": 3, "int": 0, "str": 9, "vit": 7}, "line": "sword", "name": "검사", "tier": 1, "growth": {"agi": 300, "int": 0, "str": 900, "vit": 600}, "min_wins": 150, "timidity": 30, "min_level": 100, "line_count": 1500, "promote_to": "sword_2", "min_service_days": 20}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'unit_jobs', 'sword_2', 'insert', NULL, '{"id": "sword_2", "base": {"agi": 4, "int": 0, "str": 14, "vit": 10}, "line": "sword", "name": "기사", "tier": 2, "growth": {"agi": 345, "int": 0, "str": 1035, "vit": 690}, "min_wins": 6000, "timidity": 30, "min_level": 400, "line_count": 8000, "needs_boss": true, "promote_to": "sword_3", "min_service_days": 200}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'unit_jobs', 'sword_3', 'insert', NULL, '{"id": "sword_3", "base": {"agi": 6, "int": 0, "str": 20, "vit": 14}, "line": "sword", "name": "근위기사", "tier": 3, "growth": {"agi": 390, "int": 0, "str": 1170, "vit": 780}, "timidity": 30}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_titles', 'gorer', 'insert', NULL, '{"id": "gorer", "name": "들이받는"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_titles', 'one_eyed', 'insert', NULL, '{"id": "one_eyed", "name": "외눈"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_titles', 'pack_leader', 'insert', NULL, '{"id": "pack_leader", "name": "우두머리"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_titles', 'rampage', 'insert', NULL, '{"id": "rampage", "name": "광폭한"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_titles', 'scout_captain', 'insert', NULL, '{"id": "scout_captain", "name": "척후대장"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_titles', 'sharp_eye', 'insert', NULL, '{"id": "sharp_eye", "name": "눈 밝은"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_titles', 'swift', 'insert', NULL, '{"id": "swift", "name": "날쌘"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_titles', 'thick_hide', 'insert', NULL, '{"id": "thick_hide", "name": "철갑"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_titles', 'veteran', 'insert', NULL, '{"id": "veteran", "name": "노련한"}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_traits', 'gorer', 'insert', NULL, '{"id": "gorer", "name": "들이받기", "effects": [{"type": "skill_cooldown_cut", "skill": "charge", "percent": 15}], "species": "forest_boar", "description": "돌진 재사용 대기가 {}% 짧다."}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_traits', 'one_eyed', 'insert', NULL, '{"id": "one_eyed", "name": "외눈", "effects": [{"type": "crit_chance", "points": 8}], "species": "wolf", "description": "치명타 확률이 {}%p 높다."}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_traits', 'pack_leader', 'insert', NULL, '{"id": "pack_leader", "name": "무리의 우두머리", "effects": [{"type": "skill_power", "skill": "pack_hunt", "percent": 20}], "species": "wolf", "description": "무리 사냥 위력이 {}%p 높다."}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_traits', 'rampage', 'insert', NULL, '{"id": "rampage", "name": "광폭", "effects": [{"type": "skill_power", "skill": "charge", "percent": 20}], "species": "forest_boar", "description": "돌진 첫 타 위력이 {}%p 높다."}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_traits', 'scout_captain', 'insert', NULL, '{"id": "scout_captain", "name": "척후대장", "effects": [{"type": "drop_gold_percent", "percent": 30}], "species": "orc_scout", "description": "처치하면 드롭 골드를 {}% 더 준다."}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_traits', 'sharp_eye', 'insert', NULL, '{"id": "sharp_eye", "name": "날카로운 눈", "effects": [{"stat": "accuracy", "type": "stat_percent", "percent": 15}], "species": "orc_scout", "description": "명중이 {}% 높다."}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_traits', 'swift', 'insert', NULL, '{"id": "swift", "name": "날쌘", "effects": [{"type": "move_speed_percent", "percent": 10}], "species": "wolf", "description": "이동 속도가 {}% 빠르다."}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_traits', 'thick_hide', 'insert', NULL, '{"id": "thick_hide", "name": "두꺼운 가죽", "effects": [{"stat": "defense", "type": "stat_percent", "percent": 15}], "species": "forest_boar", "description": "방어가 {}% 높다."}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);
INSERT INTO catalog.changes (version, table_name, id, op, before, after, at, source_commit) VALUES (1, 'variant_traits', 'veteran', 'insert', NULL, '{"id": "veteran", "name": "노련", "effects": [{"stat": "max_hp", "type": "stat_percent", "percent": 15}], "species": "orc_scout", "description": "최대 HP 가 {}% 높다."}'::jsonb, '1970-01-01 00:00:00+00'::timestamptz, NULL);

-- 읽기 전용 역할 (migrations/0004 와 같다)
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
