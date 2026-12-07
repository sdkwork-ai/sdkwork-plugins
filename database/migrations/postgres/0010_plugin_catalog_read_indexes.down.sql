-- sdkwork:migration
-- id: 0010_plugin_catalog_read_indexes
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Drop the catalogue read indexes and the maintained state row. The
--   state row is derived from `ai_plugin`, so no plugin fact is lost: the page
--   total falls back to `COUNT(*)` once the table is gone.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

DROP INDEX IF EXISTS idx_ai_plugin_catalog_usage;
DROP INDEX IF EXISTS idx_ai_plugin_catalog_featured_order;
DROP INDEX IF EXISTS idx_ai_plugin_catalog_newest;

DROP TABLE IF EXISTS plugin_catalog_state;

COMMIT;
