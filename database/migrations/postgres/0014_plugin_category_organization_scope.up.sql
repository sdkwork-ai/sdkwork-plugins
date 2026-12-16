-- sdkwork:migration
-- id: 0014_plugin_category_organization_scope
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Include organization in the plugin category natural key so an
--   organization can own a category code without colliding with another.
--   Existing rows remain organization 0 platform-shared taxonomy.
-- reversible: true
-- rollback: down-migration (requires unique tenant/category_code first)
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_plugin_category
    DROP CONSTRAINT IF EXISTS ai_plugin_category_tenant_id_category_code_key;
ALTER TABLE ai_plugin_category
    DROP CONSTRAINT IF EXISTS uk_ai_plugin_category_tenant_org_code;
ALTER TABLE ai_plugin_category
    ADD CONSTRAINT uk_ai_plugin_category_tenant_org_code
    UNIQUE (tenant_id, organization_id, category_code);

COMMIT;
