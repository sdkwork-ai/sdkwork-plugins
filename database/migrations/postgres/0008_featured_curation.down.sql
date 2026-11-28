-- sdkwork:migration
-- id: 0008_featured_curation
-- engine: postgres
-- module: sdkwork-plugins
-- direction: down
-- transactional: true

BEGIN;

DROP INDEX IF EXISTS idx_ai_featured_shelf_item_key;
DROP INDEX IF EXISTS idx_ai_featured_shelf_item_featured;
DROP INDEX IF EXISTS idx_ai_featured_shelf_tenant_scope;

DROP TABLE IF EXISTS ai_featured_shelf_item;
DROP TABLE IF EXISTS ai_featured_shelf;

COMMIT;
