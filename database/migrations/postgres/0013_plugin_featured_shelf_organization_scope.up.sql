-- sdkwork:migration
-- id: 0013_plugin_featured_shelf_organization_scope
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Include organization in the featured-shelf natural key so an
--   organization can curate a shelf with the same scope/code as another.
--   Existing rows keep organization 0 as platform-shared shelves.
-- reversible: true
-- rollback: down-migration (requires unique tenant/scope/code first)
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_featured_shelf
    DROP CONSTRAINT IF EXISTS ai_featured_shelf_tenant_id_scope_shelf_code_key;
ALTER TABLE ai_featured_shelf
    DROP CONSTRAINT IF EXISTS uk_ai_featured_shelf_tenant_org_scope_code;
ALTER TABLE ai_featured_shelf
    ADD CONSTRAINT uk_ai_featured_shelf_tenant_org_scope_code
    UNIQUE (tenant_id, organization_id, scope, shelf_code);

COMMIT;
