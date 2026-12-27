# postgres migrations

Incremental migrations applied after the baseline
(`ddl/baseline/postgres/0001_plugins_baseline.sql`). Migrations are
append-only: once a version is applied, its file bytes are immutable
(checksum integrity guard). The baseline already expresses their end state for
greenfield installs; the chain remains the upgrade path for databases
provisioned before a fold.

- `0002_plugin_artifact_sources` adds `ai_plugin.source_json`, the structured
  artifact source descriptor shared with the Skills artifact model.
- `0003_plugin_marketplace_metadata` adds localized category/plugin copy,
  media URLs, usage ranking and featured placement fields for the SDKWork
  Plugins catalog. Existing manifest `downloadsCount`/`usageCount` values seed
  the new usage counter when they are non-negative integer strings.
- `0004_plugin_marketplace_registry` adds the `marketplace_metadata_json`
  registry projection and its provider/catalog-URL indexes.
- `0005_plugin_catalog_completeness` widens the public plugin id, gives the
  registry entry its own identity and first-class facts, adds the
  `ai_plugin_install_target`, `ai_plugin_media`, and `ai_plugin_capability`
  tables, marks taxonomy provenance, and restores the two indexes 0004
  introduced that the consolidated baseline had absorbed without.
- `0006_plugin_installation_sync` adds `ai_plugin_installation` for the
  confirmed per-user Host installation snapshots and opens the category
  taxonomy check to `sdkwork`-owned categories.
- `0007_plugin_category_taxonomy` adds the category tree parent, Drive logo
  reference, tags and attributes columns.
- `0008_featured_curation` gives curation its own model: `ai_featured_shelf`
  (one placement, either a single item or a collection, addressed by scope) and
  `ai_featured_shelf_item` (its members, held as logical item keys rather than
  foreign keys). The same shelf tables serve plugins, skills, MCP servers and
  experts; each catalog resolves the keys into its own records.
- `0009_role_visibility_policy` replaces `ai_plugin.allowed_role_codes_json`
  with `plugin_visibility_policy`, `plugin_visibility_grant` and
  `ai_plugin.role_restricted`.
- `0010_plugin_catalog_read_indexes` adds the partial indexes the marketplace
  page orders through (`idx_ai_plugin_catalog_newest`,
  `idx_ai_plugin_catalog_featured_order`, `idx_ai_plugin_catalog_usage`) and
  `plugin_catalog_state`, the maintained per-tenant catalogue size the page
  reads instead of counting its window. The state row is derived: a page for a
  tenant without a row counts with its own predicates, and every plugin write
  refreshes the row it has.
- `0011_plugin_admin_status_index` adds
  `idx_ai_plugin_tenant_lifecycle_updated` for the admin inventory and
  tenant-wide bulk status flip.
- `0012_plugin_visibility_policy_organization_scope` scopes the role-restriction
  visibility policy by organization; existing rows remain the `0` sentinel.
- `0013_plugin_featured_shelf_organization_scope` includes `organization_id` in
  the featured-shelf natural key, so organizations can curate shelves with the
  same scope and shelf code; `0` shelves remain platform-shared.
- `0014_plugin_category_organization_scope` includes `organization_id` in the
  plugin-category natural key; `0` rows remain platform-shared taxonomy.
- `0015_plugin_upload_artifact_source` opens `ai_plugin.source_json` to the
  `upload` descriptor kind (content-addressed ZIP archives stored by this
  service) with a database integrity constraint on storage key, checksum,
  and the 10 MiB archive bound. Renumbered from a duplicate `0012` that
  collided with the visibility-policy migration (existing databases that
  recorded the upload file as version `0012` need their history row
  repointed to the visibility migration before upgrading).
- `0016_plugin_organization_scope_plugin_key` includes `organization_id` in the
  managed-plugin natural key, so an organization can own an imported plugin
  without colliding with the tenant-global (`0`) public row.
- `0017_plugin_public_market_publication` adds the explicit publication link:
  `public_market_public_id` on an organization-owned source row points at its
  derived active tenant-global (`organization_id = 0`) public clone, while
  `public_market_source_organization_id` and `public_market_source_plugin_id`
  on the clone identify its source so unpublish deletes only the derived clone.
- `0018_plugin_child_owner_scope` propagates owner scope to child rows:
  `ai_featured_shelf_item` and `plugin_visibility_grant` gain
  `organization_id` backfilled from their parent, composite ownership foreign
  keys preserve the parent `(tenant_id, organization_id)` owner on all plugin
  and shelf children, and the child query indexes lead with the owner scope.
