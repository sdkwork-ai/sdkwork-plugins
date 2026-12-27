# common seeds

Environment-independent seed scripts, applied in the order declared by
`seed.manifest.json#profiles` on `seedOnBoot` (see `database.manifest.json`).
Locale-specific display copy lives under `seeds/locales/{locale}/`.

- `001_plugin_categories.sql` seeds the SDKWork product plugin categories: code
  and development, data retrieval, document processing, database apps, image
  processing, and business apps. The inserts are idempotent and keyed by
  `(tenant_id, organization_id, category_code)`.
- `002_plugin_catalog.sql` seeds the SDKWork-authored plugin records. Four of
  them carry featured placement (orders 10, 20, 30 and 40), so the marketplace's
  featured shelf renders a full grid on a fresh deployment; a trailing
  idempotent `UPDATE` gives the same placements to a deployment seeded before
  them, and only touches rows nobody curated.
- `004_featured_shelves.sql` seeds the curated shelves: a plugin collection
  ("编辑器精选", three members) and a single plugin placement. It writes the
  `ai_featured_shelf` / `ai_featured_shelf_item` rows from
  `migrations/postgres/0008_featured_curation`, which any catalog can read by
  scope — the shelf model is not plugin-specific.
- `003_dsh_market_catalog.sql` is a generated, idempotent projection of the
  dsh-market `plugins.json` catalog plus the `updates.json` changelog: 13,464
  entries across 24 categories, their machine facts, the full registry
  projection, and the child rows for install targets (22,704 rows; 13,461
  entries carry one default target and three publish no installable target),
  media (12,092), capability disclosures (41,266), and the latest
  release/commit history recorded in the snapshot. Regenerate it with
  `pnpm db:import:dsh-market -- --input <plugins.json> --updates <updates.json>`
  after reviewing a catalog update. `node tools/verify_dsh_market_catalog.mjs
  --input <plugins.json> --updates <updates.json>` fails when any registry field
  or changelog record is missing.

The catalog record's `name_locales_json` / `description_locales_json` columns
carry every translation the registry publishes, because the marketplace
switches language at runtime without re-seeding. The active-locale display
columns and the taxonomy labels are owned by the locale seed sets; a seed file
under `common/` never selects the display language.
