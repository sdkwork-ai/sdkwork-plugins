# plugins database module

Authoritative PostgreSQL module for the Plugins capability (`ai_plugin*`,
`ai_featured_*` and `plugin_*` tables). Layout follows
DATABASE_FRAMEWORK_SPEC.md:

- `contract/` — schema.yaml, table-registry.json, prefix-registry.json.
- `ddl/baseline/postgres/` — versioned baseline DDL (0001_plugins_baseline.sql).
  The baseline expresses the end state of the whole migration chain.
- `migrations/postgres/` — incremental migrations and the upgrade path for
  databases provisioned before a baseline fold. Migrations are append-only and
  immutable once applied: `0002_plugin_artifact_sources`,
  `0003_plugin_marketplace_metadata`, `0004_plugin_marketplace_registry`,
  `0005_plugin_catalog_completeness`, `0006_plugin_installation_sync`,
  `0007_plugin_category_taxonomy`, `0008_featured_curation`,
  `0009_role_visibility_policy`, `0010_plugin_catalog_read_indexes`,
  `0011_plugin_admin_status_index`,
  `0012_plugin_visibility_policy_organization_scope`,
  `0013_plugin_featured_shelf_organization_scope`,
  `0014_plugin_category_organization_scope`,
  `0015_plugin_upload_artifact_source`,
  `0016_plugin_organization_scope_plugin_key`,
  `0017_plugin_public_market_publication`,
  `0018_plugin_child_owner_scope`. See `migrations/postgres/README.md` for the
  ordered inventory.
- `seeds/` — `seed.manifest.json` plus `common/` and per-locale sets.
- `fixtures/` — test fixtures.
- `drift/policy.yaml` — drift observation policy.

## Tables

| Table | Role |
| --- | --- |
| `ai_plugin_category` | Plugin taxonomy. `taxonomy_source` separates the SDKWork-owned categories (`sdkwork`, including the default `official` → 官方插件 / Official plugins category) from SDKWork product categories (`product`) and the imported dsh-market categories (`dsh-market`), whose display labels arrive from the locale seed sets. |
| `ai_plugin` | One managed or cataloged plugin. Registry rows carry their own identity (`catalog_provider` + `catalog_url`), owner, package/repository facts, popularity window, deprecation, and revision; `marketplace_metadata_json` keeps the registry projection. |
| `ai_plugin_install_target` | The install targets a catalog record publishes, in the order the marketplace prefers them, with exactly one default. `target_spec` is the string the Harness plugin manager accepts (`<pkg>@<version>`, `archive+<url>`, `git+<url>.git#<ref>&path:/<dir>`). |
| `ai_plugin_media` | Icon and screenshot rows, ordered per kind. |
| `ai_plugin_capability` | Capability and red-line disclosures with their check time. |
| `ai_plugin_installation` | One confirmed Host mutation per tenant, organization, user, device (`host_id`) and plugin: the action resolved to `installed` or `removed`, the package/version/spec the Host reported, and the complete catalog snapshot used at synchronization. `PUT /app/v3/api/plugin_installations/{hostId}` writes it after the Host confirms the change, keeping rows and their snapshots identical to the catalog record the client sees. |
| `ai_featured_shelf` | One curated shelf owned by an organization, or a tenant-global (`organization_id = 0`) public shelf. The natural key includes tenant, organization, scope and shelf code; organization logins read their own shelves plus the declared tenant-global public fallback, with an organization shelf shadowing the same code. |
| `ai_featured_shelf_item` | The ordered members of one shelf. Rows carry the same `(tenant_id, organization_id)` owner as the parent shelf and are constrained by a composite ownership foreign key. |
| `plugin_visibility_policy` | The per-tenant, per-organization role-restriction switch. The primary key is `(tenant_id, organization_id)`. |
| `plugin_visibility_grant` | Role grants for one plugin row. Rows carry the parent plugin's `(tenant_id, organization_id)` owner and are constrained by a composite ownership foreign key. |
| `plugin_catalog_state` | The maintained tenant-wide catalogue size and revision of one tenant (`tenant_global` scope). `item_count` answers the marketplace page total and `revision` bumps on every plugin write. It is derived data: a page for a tenant without a row counts the same predicates instead, so a database that has not written one yet still pages correctly. |

`ai_plugin.source_json` stores the SDKWork-owned artifact source used by the
admin forms (a Drive archive, an existing Drive directory, a Git repository
path, or a ZIP archive uploaded through `pluginsAdmin.uploadArchive` and
stored content-addressed by this service). The `upload` kind is opened by
migration `0015_plugin_upload_artifact_source`, whose integrity constraint
pins the storage key to the checksum plus `.zip` and the size inside the
10 MiB archive bound; artifact creation rejects an upload source whose bytes
were never stored. It is separate from the catalog's `install_target` rows:
a managed plugin authored in the admin console is not a dsh-market catalog
entry.

## dsh-market catalog snapshot

The standard seed profile includes the generated
`common/003_dsh_market_catalog.sql` — the whole public dsh-market registry
(entries, categories, install targets, media, capability disclosures, and the
`updates.json` release/commit history) plus the DeepSeek Harness official
bundles under the default `official` category — and the display sets under
`seeds/locales/{zh-CN,en-US}/`. Regenerate everything, and the recorded
snapshot, with:

```bash
node tools/import_dsh_market_catalog.mjs --input <plugins.json> --updates <updates.json>
node tools/verify_dsh_market_catalog.mjs --input <plugins.json> --updates <updates.json>
```

The source revisions, entry/child counts, and the checksums of every generated
file are recorded in `seeds/dsh-market-catalog.snapshot.json`. Identifiers are
derived from the registry's unique catalog URL, so a re-import is
order-independent and idempotent. PostgreSQL `jsonb` and text reject U+0000,
which a release body occasionally carries; the importer drops it at the SQL
boundary rather than failing the seed transaction. The registry `install` text
is kept for display only; the install target used by clients is the derived
`ai_plugin_install_target` row.

## Initialization state

This module is in **initialization state** for greenfield deployments with `baselineStrategy` set to `baseline-plus-migrations`:

1. **Baseline** — the canonical `database/ddl/baseline/postgres/0001_plugins_baseline.sql` expresses the end state of the ordered migration chain and is the fresh-install bootstrap anchor.
2. **Migrations** — `database/migrations/postgres/` keeps the immutable upgrade history from `0002_plugin_artifact_sources` through `0018_plugin_child_owner_scope`; post-baseline changes append new ordered migrations.
3. **Contract** — `contract/schema.yaml`, `contract/table-registry.json`, `contract/prefix-registry.json` and `database.manifest.json#readiness.requiredTables` register all eleven owned tables with their scope classes; `pnpm run db:materialize:contract` refreshes them from the committed DDL.
4. **Drift** — run `pnpm db:drift:check` before release.

## Commands

```bash
pnpm run db:validate
pnpm run db:materialize:contract
pnpm run db:plan
pnpm run db:init
pnpm run db:migrate
pnpm run db:seed
pnpm run db:status
pnpm run db:drift:check
```
