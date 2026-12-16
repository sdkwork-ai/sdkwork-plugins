-- sdkwork:migration
-- id: 0014_plugin_category_organization_scope
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Restore the tenant-scoped plugin category natural key.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_plugin_category
    DROP CONSTRAINT IF EXISTS uk_ai_plugin_category_tenant_org_code;
ALTER TABLE ai_plugin_category
    ADD CONSTRAINT ai_plugin_category_tenant_id_category_code_key
    UNIQUE (tenant_id, category_code);

COMMIT;
