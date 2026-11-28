-- sdkwork:migration
-- id: 0007_plugin_category_taxonomy
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Preserve category tree, logo, tag and attribute data on reversal.
--   Dropping these columns would destroy operator-curated taxonomy metadata, so
--   this down migration deliberately performs no DDL.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

-- Intentionally no-op: parent_id, icon_ref, tags_json, attributes_json and the
-- tree index are retained.
SELECT 1;

COMMIT;
