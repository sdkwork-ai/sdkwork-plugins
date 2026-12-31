# SDKWork Plugins
repository-kind: application

SDKWork Plugins is the AI capability plugin registry and marketplace module for SDKWork.
It owns plugin categories, managed plugin records, featured shelf curation, visibility
policies, per-user Host installation records, and the tenant-global public market.

## Modules

| Layer | Location | Description |
| --- | --- | --- |
| API contracts | `apis/{app-api,backend-api}/plugins/` | Owner-authored OpenAPI 3.1 authorities for the app marketplace and admin surfaces |
| Database | `database/` | PostgreSQL baseline, ordered forward migrations, contract, seeds, and drift policy |
| Rust backend | `crates/` | Contracts, SQLx repository, service layer, route crates, assembly, and standalone gateway |
| SDKs | `sdks/` | Generated `@sdkwork/plugins-app-sdk` and `@sdkwork/plugins-backend-sdk` TypeScript families |
| PC surfaces | `apps/sdkwork-plugins-pc/packages/` | Marketplace and admin React packages consuming the generated SDKs |
| Operations | `bin/`, `etc/`, `deployments/` | Standard module entrypoints, topology profiles, and deployment configuration |

## Quick Start

```bash
pnpm install
pnpm db:init && pnpm db:migrate && pnpm db:seed
pnpm dev:standalone
```

The standalone gateway serves the app API under `/app/v3/api`, the backend API under
`/backend/v3/api`, and liveness on `/healthz`.

## Verification

```bash
pnpm run check
pnpm run typecheck
pnpm run test:tools
node ../sdkwork-specs/tools/check-api-operation-patterns.mjs --workspace .
node ../sdkwork-specs/tools/check-database-framework-standard.mjs --root .
node ../sdkwork-specs/tools/check-tenant-isolation-sql.mjs --root .
```

## Documentation

- [docs/README.md](docs/README.md) — documentation index and audience routing
- [docs/product/prd/PRD.md](docs/product/prd/PRD.md) — product requirements
- [docs/architecture/tech/TECH_ARCHITECTURE.md](docs/architecture/tech/TECH_ARCHITECTURE.md) — technical architecture
- [docs/runbooks/README.md](docs/runbooks/README.md) — operator runbooks

<!-- sdkwork:open-source:start -->
## License

This repository is licensed under `AGPL-3.0-or-later`; see [LICENSE](LICENSE). When a `COMMERCIAL-LICENSE.md` file is present, it governs commercial licensing terms.

SDK integration documentation starts at [sdks/README.md](sdks/README.md). Family-level agent guides live at `sdks/<family>/AGENTS.md` with machine-readable capability indexes at `sdks/<family>/sdk-capabilities.json`.
<!-- sdkwork:open-source:end -->
