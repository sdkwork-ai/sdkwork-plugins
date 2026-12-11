-- sdkwork:migration
-- id: 0011_plugin_admin_status_index
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Serve the admin plugin inventory's lifecycle narrowing, its
--   updated-at ordering and the tenant-wide bulk status flip from one index
--   instead of a tenant scan plus sort. The marketplace reads keep their
--   partial `lifecycle_status = 1` indexes from 0010; this index covers every
--   status because the admin list filters on any of them.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

CREATE INDEX IF NOT EXISTS idx_ai_plugin_tenant_lifecycle_updated
  ON ai_plugin (tenant_id, lifecycle_status, updated_at DESC, plugin_key ASC)
  WHERE deleted_at IS NULL;

COMMIT;
