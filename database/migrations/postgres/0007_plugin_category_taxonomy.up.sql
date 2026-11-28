-- sdkwork:migration
-- id: 0007_plugin_category_taxonomy
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Align the plugin category taxonomy with the other AI-foundation
--   category surfaces: a parent reference for multi-level trees, a Drive logo
--   reference, tags and free-form attributes. Existing rows keep their current
--   flat placement and receive empty tags/attributes.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE ai_plugin_category
    ADD COLUMN IF NOT EXISTS parent_id BIGINT NOT NULL DEFAULT 0;

ALTER TABLE ai_plugin_category
    ADD COLUMN IF NOT EXISTS icon_ref VARCHAR(512);

ALTER TABLE ai_plugin_category
    ADD COLUMN IF NOT EXISTS tags_json JSONB NOT NULL DEFAULT '[]'::jsonb;

ALTER TABLE ai_plugin_category
    ADD COLUMN IF NOT EXISTS attributes_json JSONB NOT NULL DEFAULT '{}'::jsonb;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM pg_constraint
        WHERE conname = 'ck_ai_plugin_category_tags'
          AND conrelid = 'ai_plugin_category'::regclass
    ) THEN
        ALTER TABLE ai_plugin_category
            ADD CONSTRAINT ck_ai_plugin_category_tags
            CHECK (jsonb_typeof(tags_json) = 'array');
    END IF;

    IF NOT EXISTS (
        SELECT 1
        FROM pg_constraint
        WHERE conname = 'ck_ai_plugin_category_attributes'
          AND conrelid = 'ai_plugin_category'::regclass
    ) THEN
        ALTER TABLE ai_plugin_category
            ADD CONSTRAINT ck_ai_plugin_category_attributes
            CHECK (jsonb_typeof(attributes_json) = 'object');
    END IF;
END
$$;

UPDATE ai_plugin_category
SET tags_json = '[]'::jsonb
WHERE tags_json IS NULL OR jsonb_typeof(tags_json) <> 'array';

UPDATE ai_plugin_category
SET attributes_json = '{}'::jsonb
WHERE attributes_json IS NULL OR jsonb_typeof(attributes_json) <> 'object';

CREATE INDEX IF NOT EXISTS idx_ai_plugin_category_tree
    ON ai_plugin_category (tenant_id, parent_id, sort_order)
    WHERE deleted_at IS NULL;

COMMIT;
