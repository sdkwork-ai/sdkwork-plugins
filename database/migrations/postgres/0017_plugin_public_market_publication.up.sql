-- sdkwork:migration
-- id: 0017_plugin_public_market_publication
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Track explicit public-market publication links between an
--   organization-owned plugin and its derived tenant-global
--   (organization_id = 0) public clone. The source row records the active
--   clone id; the clone records its source organization and plugin id so
--   unpublish can delete only the derived clone and free the natural key.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_plugin
    ADD COLUMN IF NOT EXISTS public_market_public_id BIGINT NOT NULL DEFAULT 0;
ALTER TABLE ai_plugin
    ADD COLUMN IF NOT EXISTS public_market_source_organization_id BIGINT NOT NULL DEFAULT 0;
ALTER TABLE ai_plugin
    ADD COLUMN IF NOT EXISTS public_market_source_plugin_id BIGINT NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS idx_ai_plugin_public_market_source
    ON ai_plugin (
        tenant_id,
        organization_id,
        public_market_source_organization_id,
        public_market_source_plugin_id
    )
    WHERE deleted_at IS NULL;

COMMIT;
