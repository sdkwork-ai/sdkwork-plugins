-- sdkwork:migration
-- id: 0012_plugin_visibility_policy_organization_scope
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Scope the plugin role-restriction visibility policy by organization.
--   Existing tenant-wide policy rows become organization 0 rows.
-- reversible: true
-- rollback: down-migration (requires at most one policy row per tenant)
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE plugin_visibility_policy
    ADD COLUMN IF NOT EXISTS organization_id BIGINT NOT NULL DEFAULT 0;
ALTER TABLE plugin_visibility_policy
    DROP CONSTRAINT IF EXISTS plugin_visibility_policy_pkey;
ALTER TABLE plugin_visibility_policy
    ADD PRIMARY KEY (tenant_id, organization_id);

COMMIT;
