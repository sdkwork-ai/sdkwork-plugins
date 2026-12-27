-- sdkwork:migration
-- id: 0018_plugin_child_owner_scope
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Preserve parent owner scope on plugin child rows. Featured-shelf
--   members and role visibility grants gain organization_id backfilled from
--   their parent shelf or plugin, every plugin/shelf child carries a composite
--   ownership foreign key to its parent, and child query indexes lead with
--   (tenant_id, organization_id).
-- reversible: false
-- rollback: forward-fix (organization_id on child rows is derived owner scope
--   and dropping it would lose the enforced ownership propagation)
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s
-- contract_version: 1.3.0

BEGIN;

ALTER TABLE ai_featured_shelf_item
    ADD COLUMN IF NOT EXISTS organization_id BIGINT NOT NULL DEFAULT 0;
ALTER TABLE plugin_visibility_grant
    ADD COLUMN IF NOT EXISTS organization_id BIGINT NOT NULL DEFAULT 0;

UPDATE ai_featured_shelf_item AS item
SET organization_id = shelf.organization_id
FROM ai_featured_shelf AS shelf
WHERE shelf.id = item.featured_id
  AND shelf.tenant_id = item.tenant_id
  AND item.organization_id <> shelf.organization_id;

UPDATE plugin_visibility_grant AS grant_row
SET organization_id = plugin.organization_id
FROM ai_plugin AS plugin
WHERE plugin.id = grant_row.resource_id
  AND plugin.tenant_id = grant_row.tenant_id
  AND grant_row.organization_id <> plugin.organization_id;

UPDATE ai_plugin_install_target AS target
SET organization_id = plugin.organization_id
FROM ai_plugin AS plugin
WHERE plugin.id = target.plugin_id
  AND plugin.tenant_id = target.tenant_id
  AND target.organization_id <> plugin.organization_id;

UPDATE ai_plugin_media AS media
SET organization_id = plugin.organization_id
FROM ai_plugin AS plugin
WHERE plugin.id = media.plugin_id
  AND plugin.tenant_id = media.tenant_id
  AND media.organization_id <> plugin.organization_id;

UPDATE ai_plugin_capability AS capability
SET organization_id = plugin.organization_id
FROM ai_plugin AS plugin
WHERE plugin.id = capability.plugin_id
  AND plugin.tenant_id = capability.tenant_id
  AND capability.organization_id <> plugin.organization_id;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint
        WHERE conname = 'uk_ai_plugin_tenant_org_id'
          AND conrelid = 'ai_plugin'::regclass
    ) THEN
        ALTER TABLE ai_plugin
            ADD CONSTRAINT uk_ai_plugin_tenant_org_id
            UNIQUE (tenant_id, organization_id, id);
    END IF;
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint
        WHERE conname = 'uk_ai_featured_shelf_tenant_org_id'
          AND conrelid = 'ai_featured_shelf'::regclass
    ) THEN
        ALTER TABLE ai_featured_shelf
            ADD CONSTRAINT uk_ai_featured_shelf_tenant_org_id
            UNIQUE (tenant_id, organization_id, id);
    END IF;
END
$$;

ALTER TABLE ai_featured_shelf_item
    DROP CONSTRAINT IF EXISTS ai_featured_shelf_item_featured_id_item_key_key;
ALTER TABLE ai_featured_shelf_item
    DROP CONSTRAINT IF EXISTS uk_ai_featured_shelf_item_owner_key;
ALTER TABLE ai_featured_shelf_item
    ADD CONSTRAINT uk_ai_featured_shelf_item_owner_key
    UNIQUE (tenant_id, organization_id, featured_id, item_key);
ALTER TABLE ai_featured_shelf_item
    DROP CONSTRAINT IF EXISTS fk_ai_featured_shelf_item_shelf;
ALTER TABLE ai_featured_shelf_item
    ADD CONSTRAINT fk_ai_featured_shelf_item_shelf
    FOREIGN KEY (tenant_id, organization_id, featured_id)
    REFERENCES ai_featured_shelf (tenant_id, organization_id, id);

DROP INDEX IF EXISTS idx_ai_featured_shelf_item_featured;
CREATE INDEX IF NOT EXISTS idx_ai_featured_shelf_item_featured
    ON ai_featured_shelf_item (tenant_id, organization_id, featured_id, sort_order);
DROP INDEX IF EXISTS idx_ai_featured_shelf_item_key;
CREATE INDEX IF NOT EXISTS idx_ai_featured_shelf_item_key
    ON ai_featured_shelf_item (tenant_id, organization_id, item_key);

ALTER TABLE plugin_visibility_grant
    DROP CONSTRAINT IF EXISTS plugin_visibility_grant_pkey;
ALTER TABLE plugin_visibility_grant
    ADD PRIMARY KEY (tenant_id, organization_id, resource_id, role_code);
ALTER TABLE plugin_visibility_grant
    DROP CONSTRAINT IF EXISTS fk_plugin_visibility_grant_plugin;
ALTER TABLE plugin_visibility_grant
    ADD CONSTRAINT fk_plugin_visibility_grant_plugin
    FOREIGN KEY (tenant_id, organization_id, resource_id)
    REFERENCES ai_plugin (tenant_id, organization_id, id);

DROP INDEX IF EXISTS idx_plugin_visibility_grant_role;
CREATE INDEX IF NOT EXISTS idx_plugin_visibility_grant_role
    ON plugin_visibility_grant (tenant_id, organization_id, role_code, resource_id);

ALTER TABLE ai_plugin_install_target
    DROP CONSTRAINT IF EXISTS fk_ai_plugin_install_target_plugin;
ALTER TABLE ai_plugin_install_target
    ADD CONSTRAINT fk_ai_plugin_install_target_plugin
    FOREIGN KEY (tenant_id, organization_id, plugin_id)
    REFERENCES ai_plugin (tenant_id, organization_id, id);
DROP INDEX IF EXISTS idx_ai_plugin_install_target_plugin;
CREATE INDEX IF NOT EXISTS idx_ai_plugin_install_target_plugin
    ON ai_plugin_install_target (tenant_id, organization_id, plugin_id, source_priority)
    WHERE deleted_at IS NULL;

ALTER TABLE ai_plugin_media
    DROP CONSTRAINT IF EXISTS fk_ai_plugin_media_plugin;
ALTER TABLE ai_plugin_media
    ADD CONSTRAINT fk_ai_plugin_media_plugin
    FOREIGN KEY (tenant_id, organization_id, plugin_id)
    REFERENCES ai_plugin (tenant_id, organization_id, id);
DROP INDEX IF EXISTS idx_ai_plugin_media_plugin;
CREATE INDEX IF NOT EXISTS idx_ai_plugin_media_plugin
    ON ai_plugin_media (tenant_id, organization_id, plugin_id, media_kind, sort_order)
    WHERE deleted_at IS NULL;

ALTER TABLE ai_plugin_capability
    DROP CONSTRAINT IF EXISTS fk_ai_plugin_capability_plugin;
ALTER TABLE ai_plugin_capability
    ADD CONSTRAINT fk_ai_plugin_capability_plugin
    FOREIGN KEY (tenant_id, organization_id, plugin_id)
    REFERENCES ai_plugin (tenant_id, organization_id, id);
DROP INDEX IF EXISTS idx_ai_plugin_capability_plugin;
CREATE INDEX IF NOT EXISTS idx_ai_plugin_capability_plugin
    ON ai_plugin_capability (tenant_id, organization_id, plugin_id, disclosure_kind, sort_order)
    WHERE deleted_at IS NULL;

COMMIT;
