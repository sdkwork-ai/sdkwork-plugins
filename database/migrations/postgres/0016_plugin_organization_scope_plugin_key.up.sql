-- sdkwork:migration
-- id: 0016_plugin_organization_scope_plugin_key
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Include organization in the managed-plugin natural key so an
--   organization can own a plugin clone (for example imported from the
--   public market) without colliding with the tenant-global public row.
--   Existing rows remain at their current organization scope.
-- reversible: true
-- rollback: down-migration (requires unique tenant/plugin_key first)
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_plugin
    DROP CONSTRAINT IF EXISTS ai_plugin_tenant_id_plugin_key_key;
ALTER TABLE ai_plugin
    DROP CONSTRAINT IF EXISTS uk_ai_plugin_tenant_org_plugin_key;
ALTER TABLE ai_plugin
    ADD CONSTRAINT uk_ai_plugin_tenant_org_plugin_key
    UNIQUE (tenant_id, organization_id, plugin_key);

COMMIT;
