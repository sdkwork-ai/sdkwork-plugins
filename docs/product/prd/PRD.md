# SDKWork Plugins PRD

Status: draft
Owner: SDKWork maintainers
Application: plugins
Updated: 2026-12-28
Specs: REQUIREMENTS_SPEC.md, DOCUMENTATION_SPEC.md

## Document Map

- Add `PRD-<topic>.md` shards in this directory when the PRD grows beyond one reviewable screen.

## 1. Background And Problem

Applications on SDKWork need a shared registry for AI capability plugins: categories,
managed plugin records with installable artifacts, curated featured shelves, visibility and
role policy, and confirmed per-user Host installation state. Each organization manages its
own catalog while consuming the verified tenant's read-only base catalog and public market.

## 2. Target Users

- Platform and organization administrators managing plugin categories, records, artwork,
  archives, featured shelves, and visibility policy.
- Application users browsing the marketplace and installing or removing plugins from a Host.
- Operations engineers deploying the standalone gateway or cloud profile.

## 3. Goals And Non-Goals

Goals:

- Provide app and backend HTTP APIs backed by a single PostgreSQL schema.
- Keep every mutable record and child row bound to the verified tenant and organization
  scope, with an explicit read-only tenant-global fallback for catalog reads.
- Publish public-market records into the tenant-global bucket through provenance-tracked
  publication operations.
- Generate typed TypeScript SDKs from the authoritative OpenAPI contracts.

Non-goals:

- Executing plugin installations on the server; Host clients perform installation and
  report confirmed outcomes.
- Owning IAM, Drive, or account storage infrastructure.

## 4. Scope

- Plugin category tree CRUD, ordering, bulk status, and templates.
- Managed plugin CRUD, archive upload, bulk status, summary counts, and install targets.
- Featured shelf catalog and admin curation across plugin, skill, MCP, and expert scopes.
- Visibility policy and role grants.
- Public-market listing, import, publish/unpublish, and publication history.

## 5. User Scenarios

1. An organization admin imports a public-market plugin into their organization.
2. An organization admin creates a plugin, uploads its archive, and publishes it to the
   tenant-global public market.
3. A marketplace user lists active categories, plugins, and featured shelves, then a Host
   synchronizes the confirmed installation state.

## 6. Success Metrics

- All catalog reads stay within the verified tenant and organization scope.
- Fresh database initialization matches the committed contract with zero drift.
- API and SDK contract gates pass after every change.

## 7. Phases

- Phase 1: organization-scoped catalog, admin APIs, and contract gates.
- Phase 2: public-market lifecycle and operational runbooks.
- Phase 3: commercial packaging and multi-environment regression coverage.

## 8. Linked Requirements

See `../requirements/` when requirement documents are added.

## 9. Open Questions

None for the current organization-scoped catalog baseline.
