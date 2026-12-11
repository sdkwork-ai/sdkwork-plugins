-- sdkwork:migration
-- id: 0011_plugin_admin_status_index
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Drop the admin lifecycle index. The admin inventory and the bulk
--   flip fall back to the `(tenant_id, lifecycle_status)` index plus a sort;
--   no plugin fact depends on this index.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

DROP INDEX IF EXISTS idx_ai_plugin_tenant_lifecycle_updated;

COMMIT;
