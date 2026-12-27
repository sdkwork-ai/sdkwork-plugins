-- Featured curation seed: the shelves a fresh deployment shows.
--
-- Curation lives in its own tables (0008_featured_curation). A shelf is either a
-- single placement ('item', one member row) or a collection ('collection', many
-- member rows); members are logical item keys, so the same shelf model serves
-- plugins, skills, MCP servers and experts. The catalog resolves the keys into
-- its own records.
--
-- Idempotent: `seedOnBoot` re-runs this without duplicating shelves or members,
-- and a shelf an operator already edited keeps its own copy because the insert
-- targets the shelf's natural key with a no-op conflict.

INSERT INTO ai_featured_shelf (
    id,
    uuid,
    tenant_id,
    organization_id,
    shelf_code,
    scope,
    kind,
    title,
    description,
    title_locales_json,
    description_locales_json,
    sort_order,
    visibility,
    allowed_role_codes_json,
    attributes_json,
    lifecycle_status
)
VALUES
    (
        9320000000001,
        'featured.plugins.editor-picks',
        100001,
        0,
        'editor-picks',
        'plugin',
        'collection',
        '编辑器精选',
        '代码审查、文档解析与数据库查询三件套，一次装齐。',
        '{"zh-CN":"编辑器精选","en-US":"Editor picks"}'::jsonb,
        '{"zh-CN":"代码审查、文档解析与数据库查询三件套，一次装齐。","en-US":"Review, parse and query in one pass: install the three together."}'::jsonb,
        10,
        'public',
        '[]'::jsonb,
        '{"surface":"marketplace"}'::jsonb,
        1
    ),
    (
        9320000000002,
        'featured.plugins.web-search',
        100001,
        0,
        'web-search',
        'plugin',
        'item',
        '联网检索',
        '实时检索网页与新闻，返回带来源引用的结果摘要。',
        '{"zh-CN":"联网检索","en-US":"Web search"}'::jsonb,
        '{"zh-CN":"实时检索网页与新闻，返回带来源引用的结果摘要。","en-US":"Search the web and news in real time, with cited summaries."}'::jsonb,
        20,
        'public',
        '[]'::jsonb,
        '{"surface":"marketplace"}'::jsonb,
        1
    )
ON CONFLICT (tenant_id, organization_id, scope, shelf_code) DO NOTHING;

INSERT INTO ai_featured_shelf_item (
    id,
    uuid,
    tenant_id,
    organization_id,
    featured_id,
    item_key,
    sort_order,
    install_with_collection,
    lifecycle_status
)
VALUES
    (9321000000001, 'featured.plugins.editor-picks.1', 100001, 0, 9320000000001, 'code-reviewer', 10, TRUE, 1),
    (9321000000002, 'featured.plugins.editor-picks.2', 100001, 0, 9320000000001, 'document-parser', 20, TRUE, 1),
    (9321000000003, 'featured.plugins.editor-picks.3', 100001, 0, 9320000000001, 'sql-console', 30, TRUE, 1),
    (9321000000004, 'featured.plugins.web-search.1', 100001, 0, 9320000000002, 'web-search', 10, TRUE, 1)
ON CONFLICT (tenant_id, organization_id, featured_id, item_key) DO NOTHING;
-- Curation is one model for every catalog: these shelves file the skill, MCP and
-- expert scopes with the same tables, and the catalog that owns those records
-- resolves the keys. The plugins catalog never renders them — it reads
-- `scope = 'plugin'` only — so they are the contract a skills, connector or
-- experts catalog serves by querying its own scope.
--
-- These members also carry display copy: a surface that lists a shelf without
-- owning its records can still show the member, it just cannot install it.
--
-- Consumer status: `schema = 'plugin'` is served by this application's catalog and
-- `schema = 'skill'` by sdkwork-skills; the `mcp` and `expert` rows are the
-- contract's examples and no surface serves them yet. They stay here as the shape
-- a connector or experts catalog serves once it adopts curation, and the plugins
-- catalog never renders them because it reads `scope = 'plugin'` only.
INSERT INTO ai_featured_shelf (
    id, uuid, tenant_id, organization_id, shelf_code, scope, kind, title, description,
    title_locales_json, description_locales_json, sort_order, visibility,
    allowed_role_codes_json, attributes_json, lifecycle_status
)
VALUES
    (
        9320000000003, 'featured.skills.starter-kit', 100001, 0, 'starter-kit', 'skill', 'collection',
        '上手技能包', '把常用技能一次装齐。',
        '{"zh-CN":"上手技能包","en-US":"Starter skills"}'::jsonb,
        '{"zh-CN":"把常用技能一次装齐。","en-US":"Install the everyday skills in one pass."}'::jsonb,
        10, 'public', '[]'::jsonb, '{"surface":"marketplace"}'::jsonb, 1
    ),
    (
        9320000000004, 'featured.mcp.starter-servers', 100001, 0, 'starter-servers', 'mcp', 'collection',
        '常用连接器', '文件、检索与数据库三个常用 MCP 服务器。',
        '{"zh-CN":"常用连接器","en-US":"Everyday connectors"}'::jsonb,
        '{"zh-CN":"文件、检索与数据库三个常用 MCP 服务器。","en-US":"Files, search and database MCP servers."}'::jsonb,
        10, 'public', '[]'::jsonb, '{"surface":"marketplace"}'::jsonb, 1
    ),
    (
        9320000000005, 'featured.experts.starter-squad', 100001, 0, 'starter-squad', 'expert', 'collection',
        '起步专家团', '架构、产品与设计三位一体的起步组合。',
        '{"zh-CN":"起步专家团","en-US":"Starter squad"}'::jsonb,
        '{"zh-CN":"架构、产品与设计三位一体的起步组合。","en-US":"Architecture, product and design in one squad."}'::jsonb,
        10, 'public', '[]'::jsonb, '{"surface":"marketplace"}'::jsonb, 1
    )
ON CONFLICT (tenant_id, organization_id, scope, shelf_code) DO NOTHING;

INSERT INTO ai_featured_shelf_item (
    id, uuid, tenant_id, organization_id, featured_id, item_key, sort_order, install_with_collection,
    display_name, display_description, lifecycle_status
)
VALUES
    (9321000000011, 'featured.skills.starter-kit.1', 100001, 0, 9320000000003, 'find-skills', 10, TRUE,
     '查找技能', '按任务描述检索可用技能。', 1),
    (9321000000012, 'featured.skills.starter-kit.2', 100001, 0, 9320000000003, 'skill-creator', 20, TRUE,
     '创建技能', '把一段流程沉淀为可复用技能。', 1),
    (9321000000021, 'featured.mcp.starter-servers.1', 100001, 0, 9320000000004, 'filesystem', 10, TRUE,
     '文件系统', '受控读写本地目录。', 1),
    (9321000000022, 'featured.mcp.starter-servers.2', 100001, 0, 9320000000004, 'web-search', 20, TRUE,
     '网页检索', '检索网页并返回带来源的结果。', 1),
    (9321000000023, 'featured.mcp.starter-servers.3', 100001, 0, 9320000000004, 'postgres', 30, TRUE,
     'Postgres', '只读查询与表结构浏览。', 1),
    (9321000000031, 'featured.experts.starter-squad.1', 100001, 0, 9320000000005, 'engineering-software-architect', 10, TRUE,
     '软件架构师', '系统设计与技术选型评审。', 1),
    (9321000000032, 'featured.experts.starter-squad.2', 100001, 0, 9320000000005, 'product-manager', 20, TRUE,
     '产品经理', '需求拆解与验收标准。', 1),
    (9321000000033, 'featured.experts.starter-squad.3', 100001, 0, 9320000000005, 'design-ux-researcher', 30, TRUE,
     '体验研究员', '可用性评估与交互建议。', 1)
ON CONFLICT (tenant_id, organization_id, featured_id, item_key) DO NOTHING;
