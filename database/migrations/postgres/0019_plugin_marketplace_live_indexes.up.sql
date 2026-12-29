-- sdkwork:migration
-- id: 0019_plugin_marketplace_live_indexes
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Align existing databases with the fresh baseline marketplace
--   lookup indexes: exclude soft-deleted plugins and include tenant_id in the
--   provider lookup so tenant-scoped catalog queries use the intended index.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s
-- contract_version: 1.3.0

BEGIN;

DROP INDEX IF EXISTS idx_ai_plugin_marketplace_catalog_url;
CREATE INDEX idx_ai_plugin_marketplace_catalog_url
    ON ai_plugin ((marketplace_metadata_json ->> 'catalogUrl'))
    WHERE marketplace_metadata_json IS NOT NULL AND deleted_at IS NULL;

DROP INDEX IF EXISTS idx_ai_plugin_marketplace_provider;
CREATE INDEX idx_ai_plugin_marketplace_provider
    ON ai_plugin ((marketplace_metadata_json ->> 'provider'), tenant_id)
    WHERE marketplace_metadata_json IS NOT NULL AND deleted_at IS NULL;

COMMIT;
