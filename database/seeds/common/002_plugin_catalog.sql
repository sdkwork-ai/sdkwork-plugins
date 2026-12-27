-- Plugin catalog seed: the marketplace entries every fresh deployment offers.
--
-- The category registry alone leaves the cloud catalog empty, so the admin
-- console and the marketplace page both render a category tree with nothing
-- filed under it. These rows file one plugin per seeded category and two
-- role-restricted entries, which is what makes the catalog's category filter
-- and its "my roles" scope observable instead of theoretical. Four entries
-- carry featured placement, so the marketplace's featured shelf shows a full
-- grid on a fresh deployment instead of a half-empty one. Idempotent:
-- `seedOnBoot` re-runs this on every start without duplicating or resurrecting
-- a renamed plugin.

INSERT INTO ai_plugin (
    id,
    uuid,
    tenant_id,
    organization_id,
    owner_user_id,
    plugin_key,
    name,
    description,
    usage_count,
    is_featured,
    featured_order,
    featured_title_locales_json,
    featured_description_locales_json,
    category_id,
    category_code,
    version_label,
    provider,
    implementation_type,
    visibility,
    manifest_json,
    install_status,
    lifecycle_status,
    tags_json,
    role_restricted
)
VALUES
    (
        9310000000001,
        'plugin.code.reviewer',
        100001,
        0,
        0,
        'code-reviewer',
        '代码审查助手',
        '按仓库规范审查改动，输出可执行的修复建议与风险清单。',
        3200,
        TRUE,
        10,
        '{"zh-CN":"代码审查助手","en-US":"Code Review Assistant"}'::jsonb,
        '{"zh-CN":"按仓库规范审查改动，输出可执行的修复建议与风险清单。","en-US":"Review changes against repository rules and return actionable fixes with a risk list."}'::jsonb,
        9300000000001,
        'code-development',
        '1.2.0',
        'SDKWork',
        'sdkwork-native',
        'tenant',
        '{"authorName":"SDKWork","capabilities":["改动审查","风险清单","修复建议"],"apiSchemaType":"OpenAPI","version":"1.2.0","rating":4.7,"downloadsCount":3200}'::jsonb,
        'available',
        1,
        '["code","review","quality"]'::jsonb,
        FALSE
    ),
    (
        9310000000002,
        'plugin.web-search',
        100001,
        0,
        0,
        'web-search',
        '联网检索',
        '实时检索网页与新闻，返回带来源引用的结果摘要。',
        5200,
        TRUE,
        20,
        '{"zh-CN":"联网检索","en-US":"Web Search"}'::jsonb,
        '{"zh-CN":"实时检索网页与新闻，返回带来源引用的结果摘要。","en-US":"Search the web and news in real time, with cited result summaries."}'::jsonb,
        9300000000002,
        'data-retrieval',
        '1.4.1',
        'SDKWork',
        'sdkwork-native',
        'public',
        '{"authorName":"SDKWork","capabilities":["实时检索","来源引用","新闻聚合"],"apiSchemaType":"OpenAPI","version":"1.4.1","rating":4.6,"downloadsCount":5200}'::jsonb,
        'available',
        1,
        '["search","retrieval","news"]'::jsonb,
        FALSE
    ),
    (
        9310000000003,
        'plugin.document-parser',
        100001,
        0,
        0,
        'document-parser',
        '通用文件解析器',
        '解析 PDF、Word、Excel 与 Markdown，输出结构化文本与表格。',
        4300,
        TRUE,
        30,
        '{"zh-CN":"通用文件解析器","en-US":"Universal Document Parser"}'::jsonb,
        '{"zh-CN":"解析 PDF、Word、Excel 与 Markdown，输出结构化文本与表格。","en-US":"Parse PDF, Word, Excel and Markdown into structured text and tables."}'::jsonb,
        9300000000003,
        'document-processing',
        '2.0.1',
        'SDKWork',
        'sdkwork-native',
        'tenant',
        '{"authorName":"SDKWork","capabilities":["PDF 解析","Office 解析","结构化提取"],"apiSchemaType":"OpenAPI","version":"2.0.1","rating":4.6,"downloadsCount":4300}'::jsonb,
        'available',
        1,
        '["document","pdf","office"]'::jsonb,
        FALSE
    ),
    (
        9310000000004,
        'plugin.sql-console',
        100001,
        0,
        0,
        'sql-console',
        '数据库连接器',
        '安全连接 PostgreSQL、MySQL 与 SQLite，执行只读查询并导出结果集。',
        3100,
        TRUE,
        40,
        '{"zh-CN":"数据库连接器","en-US":"Database Connector"}'::jsonb,
        '{"zh-CN":"安全连接 PostgreSQL、MySQL 与 SQLite，执行只读查询并导出结果集。","en-US":"Connect to PostgreSQL, MySQL and SQLite safely, run read-only queries and export result sets."}'::jsonb,
        9300000000004,
        'database-apps',
        '1.3.0',
        'SDKWork',
        'rig-rust',
        'tenant',
        '{"authorName":"SDKWork","capabilities":["SQL 查询","结果导出","只读校验"],"apiSchemaType":"OpenAPI","version":"1.3.0","rating":4.5,"downloadsCount":3100}'::jsonb,
        'available',
        1,
        '["database","sql","export"]'::jsonb,
        FALSE
    ),
    (
        9310000000005,
        'plugin.ocr',
        100001,
        0,
        0,
        'ocr-recognition',
        'OCR 文字识别',
        '识别图片中的中英文混排文字，支持表格还原与多语言。',
        2800,
        FALSE,
        0,
        '{}'::jsonb,
        '{}'::jsonb,
        9300000000005,
        'image-processing',
        '1.1.3',
        'SDKWork',
        'sdkwork-native',
        'tenant',
        '{"authorName":"SDKWork","capabilities":["OCR 识别","表格还原","多语言"],"apiSchemaType":"OpenAPI","version":"1.1.3","rating":4.4,"downloadsCount":2800}'::jsonb,
        'available',
        1,
        '["image","ocr","vision"]'::jsonb,
        FALSE
    ),
    (
        9310000000006,
        'plugin.stripe-pay',
        100001,
        0,
        0,
        'stripe-pay',
        'Stripe 支付网关',
        '集成 Stripe 支付网关，支持订阅、退款与对账。',
        1900,
        FALSE,
        0,
        '{}'::jsonb,
        '{}'::jsonb,
        9300000000006,
        'business-apps',
        '1.0.8',
        'SDKWork',
        'openai-agents',
        'tenant',
        '{"authorName":"SDKWork","capabilities":["支付收款","订阅管理","退款处理"],"apiSchemaType":"OpenAPI","version":"1.0.8","rating":4.6,"downloadsCount":1900}'::jsonb,
        'available',
        1,
        '["payment","billing","commerce"]'::jsonb,
        FALSE
    ),
    (
        9310000000007,
        'plugin.release-notes',
        100001,
        0,
        0,
        'release-notes',
        '版本发布说明',
        '从提交记录与合并请求生成发布说明，按模块分组并标注破坏性变更。',
        640,
        FALSE,
        0,
        '{}'::jsonb,
        '{}'::jsonb,
        9300000000001,
        'code-development',
        '0.9.2',
        'SDKWork',
        'sdkwork-native',
        'tenant',
        '{"authorName":"SDKWork","capabilities":["发布说明","变更分组","破坏性变更标注"],"apiSchemaType":"OpenAPI","version":"0.9.2","rating":4.3,"downloadsCount":640}'::jsonb,
        'available',
        1,
        '["release","changelog","git"]'::jsonb,
        TRUE
    ),
    (
        9310000000008,
        'plugin.contract-audit',
        100001,
        0,
        0,
        'contract-audit',
        '合同条款审阅',
        '逐条比对合同条款与法务模板，输出差异与风险等级。',
        410,
        FALSE,
        0,
        '{}'::jsonb,
        '{}'::jsonb,
        9300000000003,
        'document-processing',
        '0.8.0',
        'SDKWork',
        'sdkwork-native',
        'tenant',
        '{"authorName":"SDKWork","capabilities":["条款比对","风险分级","模板校验"],"apiSchemaType":"OpenAPI","version":"0.8.0","rating":4.2,"downloadsCount":410}'::jsonb,
        'available',
        1,
        '["legal","contract","audit"]'::jsonb,
        TRUE
    )
ON CONFLICT (tenant_id, organization_id, plugin_key) DO NOTHING;

-- Role scope used to live in `ai_plugin.allowed_role_codes_json`; migration
-- `0009_role_visibility_policy` normalized it into `plugin_visibility_grant`
-- and dropped the column. The two restricted entries above therefore seed
-- their grants here instead of as a trailing array on the VALUES row. Rows that
-- already exist (ON CONFLICT DO NOTHING) still get their grants, so a catalog
-- seeded before this split converges on re-seed. The tenant switch in
-- `plugin_visibility_policy` stays off, so a fresh deployment shows the whole
-- catalog while the admin role scope remains observable.
INSERT INTO plugin_visibility_grant (tenant_id, organization_id, resource_id, role_code)
SELECT plugin.tenant_id, plugin.organization_id, plugin.id, grant_row.role_code
FROM (VALUES
    ('release-notes', 'org_operations'),
    ('contract-audit', 'org_admin'),
    ('contract-audit', 'org_auditor')
) AS grant_row(plugin_key, role_code)
JOIN ai_plugin AS plugin
  ON plugin.tenant_id = 100001
 AND plugin.organization_id = 0
 AND plugin.plugin_key = grant_row.plugin_key
ON CONFLICT (tenant_id, organization_id, resource_id, role_code) DO NOTHING;

UPDATE ai_plugin AS plugin
SET role_restricted = TRUE
WHERE plugin.tenant_id = 100001
  AND plugin.organization_id = 0
  AND plugin.plugin_key IN ('release-notes', 'contract-audit')
  AND plugin.role_restricted = FALSE;

-- Deployments seeded before featured placement covered four entries gain the
-- extra placements. Only a row nobody curated moves: a featured row, or one
-- carrying a featured order or featured copy, keeps whatever the operator set,
-- so re-seeding never resurrects a deliberate un-featuring.
UPDATE ai_plugin AS plugin
SET is_featured = TRUE,
    featured_order = value.featured_order,
    featured_title_locales_json = value.title_locales,
    featured_description_locales_json = value.description_locales
FROM (VALUES
    ('document-parser', 30,
     '{"zh-CN":"通用文件解析器","en-US":"Universal Document Parser"}'::jsonb,
     '{"zh-CN":"解析 PDF、Word、Excel 与 Markdown，输出结构化文本与表格。","en-US":"Parse PDF, Word, Excel and Markdown into structured text and tables."}'::jsonb),
    ('sql-console', 40,
     '{"zh-CN":"数据库连接器","en-US":"Database Connector"}'::jsonb,
     '{"zh-CN":"安全连接 PostgreSQL、MySQL 与 SQLite，执行只读查询并导出结果集。","en-US":"Connect to PostgreSQL, MySQL and SQLite safely, run read-only queries and export result sets."}'::jsonb)
) AS value(plugin_key, featured_order, title_locales, description_locales)
WHERE plugin.tenant_id = 100001
  AND plugin.organization_id = 0
  AND plugin.plugin_key = value.plugin_key
  AND plugin.is_featured = FALSE
  AND plugin.featured_order = 0
  AND plugin.featured_title_locales_json = '{}'::jsonb
  AND plugin.featured_description_locales_json = '{}'::jsonb;
