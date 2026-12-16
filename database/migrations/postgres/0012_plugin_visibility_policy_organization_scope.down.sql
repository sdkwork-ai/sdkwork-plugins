-- sdkwork:migration
-- id: 0012_plugin_visibility_policy_organization_scope
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Restore the tenant-wide plugin visibility policy primary key.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE plugin_visibility_policy
    DROP CONSTRAINT IF EXISTS plugin_visibility_policy_pkey;
ALTER TABLE plugin_visibility_policy
    ADD PRIMARY KEY (tenant_id);
ALTER TABLE plugin_visibility_policy
    DROP COLUMN IF EXISTS organization_id;

COMMIT;
