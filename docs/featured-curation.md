# Featured curation in the plugins catalog

The plugin catalog curates its featured placements with the shared featured
capability: `@sdkwork/featured-contracts` (shapes),
`@sdkwork/featured-pc-react` (rendering) and `sdkwork-featured-contract` (Rust
shapes). This catalog owns the **store** and the **routes**; the shape and the
rendering are the capability's.

## Store

`ai_featured_shelf` + `ai_featured_shelf_item`
(`database/migrations/postgres/0008_featured_curation.up.sql`, folded into the
baseline). A shelf is one placement (`kind = 'item'`, exactly one member) or a
collection (`kind = 'collection'`, at least one member). Members are plugin keys,
never foreign keys: the catalog resolves them.

## Routes

| Surface | Route | Permission |
| --- | --- | --- |
| Catalog | `GET /app/v3/api/featured_shelves?scope=plugin` | `plugins.marketplace.read` |
| Admin | `PUT /backend/v3/api/plugins/featured_shelves/{scope}/{shelfCode}` | `plugins.admin.featured.manage` |
| Admin | `DELETE /backend/v3/api/plugins/featured_shelves/{scope}/{shelfCode}` | `plugins.admin.featured.manage` |

`PUT` carries the shelf's whole member set, so the same request edits copy,
order and membership, and the write is one transaction: it either lands
entirely or not at all. Validation rejects a `kind` that disagrees with its
member count, duplicate member keys, an unknown scope, and a missing title.

## Visibility

For `scope=plugin` the App route enforces the shelf as a security boundary in
two independent steps:

1. The shelf's own `visibility` and `allowed_role_codes`. `tenant`/`public`
   shelves are open to the caller's tenant, `organization` shelves match the
   caller's organization scope, and `private` shelves belong to their creator.
   Role grants further narrow the shelf only while the tenant's
   `plugin_visibility_policy` is enabled.
2. Each member's plugin catalog visibility: role policy, organization/owner
   audience, active lifecycle and a non-disabled category.

A shelf whose visible member set is empty is omitted, and `totalItems`/page
information are computed from the filtered shelf set. The admin route keeps the
full curation, including hidden members, for editing. The plugin App API reads
the policy row on every request; there is no process-local policy cache, so an
admin policy change applies to the next read in every instance.

The shared route also answers `scope=skill|mcp|expert` because existing clients
already rely on it for those curated shelves. Those catalogs' role policies and
resource visibility live in their own repositories and are not available to
this repository, so for those scopes the shared route still returns curation
unchanged. The owning catalog's dedicated App API must enforce its own
shelf-and-member visibility: MCP has `/app/v3/api/mcp/featured_shelves`; Skills
and Agents still need their own dedicated App routes (or an equivalent
cross-catalog visibility contract). This remains an open cross-repository gap,
not something the plugins repository can close safely without breaking the
existing shared-route clients.

## Rendering

`MarketplacePage` maps the served shelves with `shelvesFromPayload` and renders
`<FeaturedShelfView>`. When the deployment serves no shelves, the page falls
back to `shelvesFromEntries` over the records marked featured — a compatibility
path, documented in the capability README, that keeps an un-migrated deployment
rendering.

## Typing

The generated app and backend SDKs own the wire types
(`FeaturedShelfRecord`, `UpsertFeaturedShelfCommand`); the Rust service returns
`sdkwork_featured_contract::FeaturedShelfRecord`. The catalog holds no third copy.
