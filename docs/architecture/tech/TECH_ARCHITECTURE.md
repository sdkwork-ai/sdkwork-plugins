# SDKWork Plugins Technical Architecture

Status: active
Owner: SDKWork maintainers
Updated: 2026-12-28
Specs: `ARCHITECTURE_DECISION_SPEC.md`, `WEB_FRAMEWORK_SPEC.md`, `DATABASE_FRAMEWORK_SPEC.md`, `APP_SPEC.md`

## 1. Architecture Overview

`sdkwork-plugins` is a standalone SDKWork module that owns the plugin registry and
marketplace domain end to end:

```text
OpenAPI authorities (apis/)
  -> sdkgen SDK families (sdks/)
  -> React packages (apps/sdkwork-plugins-pc/packages/)
  -> sdkwork-web-framework route crates (Rust)
  -> Plugins service + SQLx repository
  -> sdkwork-database module (database/)
```

HTTP traffic enters through `sdkwork-api-plugins-standalone-gateway`. The host consumes
the app and backend route contributions and the process-shared PostgreSQL pool exported by
`sdkwork-api-plugins-assembly`, then applies one Web Framework pipeline.

## 2. Technology Choices

| Layer | Choice |
| --- | --- |
| HTTP runtime | Rust + Axum + `sdkwork-web-framework` |
| Persistence | PostgreSQL via `sdkwork-database` + SQLx |
| Contracts | Owner-authored OpenAPI 3.1 + `sdkwork-v3` envelope profile |
| SDKs | Generated TypeScript app and backend SDK families |
| Clients | React packages for marketplace and admin surfaces |
| Configuration | Typed topology profiles under `etc/topology/` |

## 3. System Boundaries And Modules

- **Contracts:** `sdkwork-plugins-contract` — operation ids, permissions, records, templates
- **Repository:** `sdkwork-intelligence-plugins-repository-sqlx` — PostgreSQL queries and transactions
- **Service:** `sdkwork-intelligence-plugins-service` — command validation, catalog scope, in-memory repository
- **Routes:** `sdkwork-routes-plugins-{app,backend}-api` — HTTP manifests, handlers, envelopes
- **Assembly:** `sdkwork-api-plugins-assembly` — shared database pool and route composition
- **Gateway:** `sdkwork-api-plugins-standalone-gateway` — standalone server binary

Plugins does not own IAM or Drive. It integrates IAM through `sdkwork-iam-web-adapter`
and routes plugin archive/image uploads through the Drive client.

## 4. Data Ownership And Scope

All mutable tables bind `(tenant_id, organization_id)`. `plugin_catalog_state` is the
tenant-global read model. Public-market operations clone authorized organization records
into explicitly provenance-tracked tenant-global rows and never widen reads through the
catalog fallback.

The database contract lives in `database/contract/schema.yaml`; `database/ddl/baseline/`
is the fresh-install authority and `database/migrations/postgres/` holds ordered forward
migrations. Fresh-baseline and migration-chain equivalence and committed-contract drift
are enforced by repository tests.

## 5. API And SDK Ownership

- App API (`/app/v3/api`) serves the marketplace catalog, categories, featured shelves,
  and Host installation synchronization.
- Backend API (`/backend/v3/api`) serves administration, public-market publication, and
  template catalogs.
- Operation ids use resource-prefixed names (`marketplace.*`, `plugins.*`,
  `pluginCategories.*`, `featuredShelves.*`) and are mirrored by the Rust route manifests
  and generated SDKs.

## 6. Security, Privacy, And Observability

- App and backend routes authenticate through IAM-backed dual-token resolution.
- Every request resolves tenant and organization scope before repository access.
- Success responses use `SdkWorkApiResponse`; errors use `ProblemDetail`.
- `/healthz` reports process liveness and database readiness.

## 7. Deployment And Runtime Topology

`specs/topology.spec.json` (schema v5) declares standalone and cloud profiles with
`etc/topology/*.env` profile files. The standalone server binds the application public
ingress; cloud profiles declare the platform API gateway surface. The PC browser surface
uses `apps/sdkwork-plugins-pc/etc/sdkwork.deployment.config.json` and its runtime-env
sources.

Deployment handoff:

- `agent.app.config.json` — application identity, packages, and release metadata
- `agent.workflow.json` — CI/release lifecycle and sibling dependency materialization
- `bin/lib/module.sh` — standard module wiring and health path
- [docs/runbooks/](../../runbooks/README.md) — operator procedures
