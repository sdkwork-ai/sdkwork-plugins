# apis

OpenAPI authorities for **sdkwork-plugins**. Hand-authored to match the route
crate manifests and handlers exactly.

| Authority | Path | Surface |
|-----------|------|---------|
| App (marketplace catalog) | `app-api/plugins/plugins-app-api.openapi.json` | `/app/v3/api/*` |
| Backend (admin) | `backend-api/plugins/plugins-backend-api.openapi.json` | `/backend/v3/api/*` |

## Backend routes (tag `plugins-admin`)

| Method | Path | Operation | Permission | Success |
|--------|------|-----------|------------|---------|
| GET | `/backend/v3/api/plugin_categories` | `pluginCategories.list` | `plugins.admin.category.read` | 200 `data.items` + `data.pageInfo` |
| POST | `/backend/v3/api/plugin_categories` | `pluginCategories.create` | `plugins.admin.category.manage` | 201 `data.item` |
| PATCH | `/backend/v3/api/plugin_categories/{categoryCode}` | `pluginCategories.update` | `plugins.admin.category.manage` | 200 `data.item` |
| DELETE | `/backend/v3/api/plugin_categories/{categoryCode}` | `pluginCategories.delete` | `plugins.admin.category.manage` | 204, no JSON body |
| POST | `/backend/v3/api/plugin_categories/{categoryCode}/move_category` | `pluginCategories.moveCategory` | `plugins.admin.category.manage` | 200 `data.accepted` |
| GET | `/backend/v3/api/plugins` | `plugins.list` | `plugins.admin.plugin.read` | 200 `data.items` + `data.pageInfo` |
| GET | `/backend/v3/api/plugins/summary` | `plugins.summary.retrieve` | `plugins.admin.plugin.read` | 200 `data` (`total`, `active`, `draft`, `featured`) |
| POST | `/backend/v3/api/plugins` | `plugins.create` | `plugins.admin.plugin.manage` | 201 `data.item` |
| POST | `/backend/v3/api/plugins/upload_archive` | `plugins.uploadArchive` | `plugins.admin.plugin.manage` | 200 `data` (stored-archive descriptor) |
| PUT | `/backend/v3/api/plugins/{pluginKey}` | `plugins.update` | `plugins.admin.plugin.manage` | 200 `data.item` |
| DELETE | `/backend/v3/api/plugins/{pluginKey}` | `plugins.delete` | `plugins.admin.plugin.manage` | 204, no JSON body |

## App routes (tag `plugins`)

| Method | Path | Operation | Permission | Success |
|--------|------|-----------|------------|---------|
| GET | `/app/v3/api/plugins` | `marketplace.list` | `plugins.marketplace.read` | 200 `data.items` + `data.pageInfo` |
| GET | `/app/v3/api/plugins/{pluginKey}` | `marketplace.retrieve` | `plugins.marketplace.read` | 200 `data.item` |
| GET | `/app/v3/api/plugin_categories` | `pluginCategories.list` | `plugins.marketplace.read` | 200 `data.items` + `data.pageInfo` |
| GET | `/app/v3/api/featured_shelves` | `featuredShelves.list` | `plugins.marketplace.read` | 200 `data.items` + `data.pageInfo` |
| PUT | `/app/v3/api/plugin_installations/{hostId}` | `pluginInstallations.update` | `plugins.marketplace.install` | 200 `data.item` |

The catalog record includes localized copy, icon and featured-card media,
featured ordering, a usage count, the registry facts captured at import time
and its ranked install targets (`installTarget` is the stored default target,
`installTargets` is ordered by source priority). Installation itself is a local
Host action performed by the client's Host profile; no SDKWork API executes it
and no SDKWork-side install permission gates it.

## Wire contract

- Success envelope: `SdkWorkApiResponse` with `code: 0`, `data`, `traceId`
  (`API_SPEC.md` section 4.5). Errors: HTTP 4xx/5xx `application/problem+json`.
- All list routes accept `SdkWorkListQuery`: `page` (default 1), `page_size`
  (default 20, max 200), `q` (free-text), `cursor` (rejected: offset only).
- The App marketplace plugin list accepts `featured_only=true` to return only
  featured plugins ordered by configured featured order, then usage count and
  plugin key, before pagination. Visibility, category and role filters still
  apply.
- The App marketplace plugin list accepts `sort=updated_at_desc` or
  `sort=usage_count_desc`. Omitting `sort` preserves the existing newest-first
  order. Usage-count sorting is applied before pagination. When
  `featured_only=true`, featured ordering takes precedence.
- The two catalog list routes (`GET /app/v3/api/plugins` and
  `GET /backend/v3/api/plugins`) additionally accept the catalog view filters:
  - `category_code` — one `ai_plugin_category.category_code`; omitted or `all`
    keeps every category.
  - `role_codes` — comma-separated IAM role codes of the signed-in caller. An
    empty value is the all-data view; a value keeps the plugins naming one of
    those roles plus the plugins open to every role (empty
    `allowed_role_codes`). Neither filter widens tenant or visibility scoping.

- `GET /backend/v3/api/plugins/summary` accepts the list's `q`, `category_code`,
  `role_codes` and `lifecycle_status` filters (no pagination) and counts every
  non-deleted plugin matching them in the caller's resolved tenant and
  organization scope. `total` equals the matching list total; `active` and
  `draft` count those lifecycle statuses and `featured` counts featured rows.
  Each count is an int64 decimal string.

- Category lifecycle is admin-owned: `createCategory` appends an omitted
  `sortOrder` after the last sibling, `updateCategory` patches only the fields
  it carries (including `lifecycleStatus` for enable/disable), and
  `deleteCategory` is a soft delete that is refused while the category still
  owns children or live plugins reference its code/descendants. `moveCategory`
  swaps one category with its sibling and renumbers only that sibling group in
  one statement, so legacy duplicate `sort_order` values converge on a strict
  order without disturbing another parent's children.

- Categories form a tree through `parentId` (`0` is the top-level sentinel).
  Create/update validate self-parenting, cycles and a maximum depth of five
  levels. `tags` (up to 20, each up to 64 characters, case-insensitively
  de-duplicated) and `attributes` (up to 50 key/value pairs, key up to 64 and
  value up to 512 characters) are free-form taxonomy metadata; `iconRef` stores
  a `drive://spaces/.../nodes/...` image reference used as the category logo.

- int64 wire fields (`id`, `organizationId`, `ownerUserId`, `version`,
  `categoryId`, `parentId`, `starsCount`, `downloadsCount`) are decimal strings
  with `x-sdkwork-int64-string: true` (`API_SPEC.md` section 13.6).
- Catalog reads (`GET /app/v3/api/plugins` and
  `GET /app/v3/api/plugins/{pluginKey}`) are scoped by `ai_plugin.visibility`:
  `tenant`/`public` are visible to every caller of the tenant, `organization`
  only inside the caller's `organization_id` (`0` is the tenant-level
  sentinel), and `private` only to the `owner_user_id`. Backend admin reads
  stay tenant-wide and unscoped.
- Record and command property names are camelCase, matching the Rust serde
  `rename_all = "camelCase"` projections in `sdkwork-plugins-contract`.
- Plugin artifact sources mirror the Skills contract: `drive_file`,
  `drive_directory`, `git`, and `upload`. The `upload` descriptor
  (`storageKey` = lowercase SHA-256 + `.zip`, `checksumSha256`, decimal-string
  `sizeBytes`) is only issued by `plugins.uploadArchive`, which stores
  the ZIP (10 MiB decoded bound, entry/expansion safety checks, optional
  `plugin.json`/`manifest.json` detection) content-addressed under
  `SDKWORK_PLUGINS_ARCHIVE_ROOT`; plugin create/update reject an upload
  source whose bytes were never stored.

## SDK generation

```bash
node sdks/sdkwork-plugins-backend-sdk/bin/generate-sdk.mjs --language typescript
node sdks/sdkwork-plugins-app-sdk/bin/generate-sdk.mjs --language typescript
```
