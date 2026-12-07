-- sdkwork:migration
-- id: 0010_plugin_catalog_read_indexes
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Serve the marketplace catalogue page from an index instead of a
--   sequential scan. Two partial indexes give the newest-first and featured
--   placement orders their order, a third gives the usage ranking its own, and
--   `plugin_catalog_state` keeps the exact per-tenant catalogue size so one
--   page no longer carries a `COUNT(*) OVER()` window count.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

CREATE INDEX IF NOT EXISTS idx_ai_plugin_catalog_newest
  ON ai_plugin (tenant_id, updated_at DESC, plugin_key)
  WHERE deleted_at IS NULL AND lifecycle_status = 1;

CREATE INDEX IF NOT EXISTS idx_ai_plugin_catalog_featured_order
  ON ai_plugin (tenant_id, featured_order, plugin_key)
  WHERE deleted_at IS NULL AND lifecycle_status = 1 AND is_featured;

CREATE INDEX IF NOT EXISTS idx_ai_plugin_catalog_usage
  ON ai_plugin (tenant_id, usage_count DESC, updated_at DESC, plugin_key)
  WHERE deleted_at IS NULL AND lifecycle_status = 1;

CREATE TABLE IF NOT EXISTS plugin_catalog_state (
  tenant_id   BIGINT PRIMARY KEY,
  revision    BIGINT NOT NULL DEFAULT 1,
  item_count  BIGINT NOT NULL DEFAULT 0,
  refreshed_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

COMMIT;
