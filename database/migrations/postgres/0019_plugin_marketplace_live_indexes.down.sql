-- sdkwork:migration
-- id: 0019_plugin_marketplace_live_indexes
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Restore the previous marketplace lookup index definitions.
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
    WHERE marketplace_metadata_json IS NOT NULL;

DROP INDEX IF EXISTS idx_ai_plugin_marketplace_provider;
CREATE INDEX idx_ai_plugin_marketplace_provider
    ON ai_plugin ((marketplace_metadata_json ->> 'provider'))
    WHERE marketplace_metadata_json IS NOT NULL;

COMMIT;
