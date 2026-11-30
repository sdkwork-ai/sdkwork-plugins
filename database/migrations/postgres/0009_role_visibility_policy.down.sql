-- sdkwork:migration
-- id: 0009_role_visibility_policy
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Preserve plugin visibility data on reversal. Dropping the grant table
--   would destroy every tenant's role assignment, so this down migration
--   deliberately performs no DDL.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

-- Intentionally no-op: the grant table and policy switch are retained.
SELECT 1;

COMMIT;
