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
