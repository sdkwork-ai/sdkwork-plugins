-- sdkwork:migration
-- id: 0016_plugin_organization_scope_plugin_key
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Restore the tenant-scoped managed-plugin natural key.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_plugin
    DROP CONSTRAINT IF EXISTS uk_ai_plugin_tenant_org_plugin_key;
ALTER TABLE ai_plugin
    ADD CONSTRAINT ai_plugin_tenant_id_plugin_key_key
    UNIQUE (tenant_id, plugin_key);

COMMIT;
