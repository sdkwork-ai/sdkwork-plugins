-- sdkwork:migration
-- id: 0017_plugin_public_market_publication
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Drop the public-market publication link columns and their
--   provenance index. Publication rows remain ordinary plugin rows.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

DROP INDEX IF EXISTS idx_ai_plugin_public_market_source;

ALTER TABLE ai_plugin
    DROP COLUMN IF EXISTS public_market_source_plugin_id;
ALTER TABLE ai_plugin
    DROP COLUMN IF EXISTS public_market_source_organization_id;
ALTER TABLE ai_plugin
    DROP COLUMN IF EXISTS public_market_public_id;

COMMIT;
