-- sdkwork:migration
-- id: 0013_plugin_featured_shelf_organization_scope
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Restore the tenant-scoped featured-shelf natural key.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_featured_shelf
    DROP CONSTRAINT IF EXISTS uk_ai_featured_shelf_tenant_org_scope_code;
ALTER TABLE ai_featured_shelf
    ADD CONSTRAINT ai_featured_shelf_tenant_id_scope_shelf_code_key
    UNIQUE (tenant_id, scope, shelf_code);

COMMIT;
