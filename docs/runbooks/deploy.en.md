# Runbook — sdkwork-plugins deploy / upgrade / rollback

Environments: `development|test|staging|demo|production`. Operate through the standard
`bin/` entrypoints. Image reference:
`registry.sdkwork.com/apps/sdkwork-plugins-standalone:<version>` (version from
`agent.app.config.json` `release.currentVersion`).

## 1. Build and verify

```bash
pnpm run check
pnpm run typecheck
cargo test --workspace
bin/apps-build.sh --environment production
```

## 2. Deploy

```bash
bin/apps-deploy.sh --environment <development|test|staging|demo|production>
bin/docker-image.sh build
bin/docker-deploy.sh install --environment production --yes
```

Wait for the `/healthz` health gate after deployment; `/readyz` reports PostgreSQL
readiness. Apply database migrations with `pnpm db:migrate` or the deployment's migration
step. Migrations are forward-only.

## 3. Upgrade

```bash
bin/apps-deploy.sh --environment staging
bin/docker-deploy.sh upgrade --environment staging --image-tag <version>
```

Take a database backup before upgrading staging/demo/production (see `backup-restore.md`).

## 4. Verify

```bash
bin/doctor.sh --environment staging
bin/docker-deploy.sh status --environment staging
```

## 5. Rollback and retire

Confirm the target image and migration compatibility before rollback; incompatible schemas
recover only through data restore. Historical state lives in the deployment ledger
`release-state/<env>/ledger.jsonl`.

```bash
bin/docker-deploy.sh rollback --environment staging --to <previous-version>
bin/docker-deploy.sh down --environment staging
```

Back up and confirm the maintenance window with stakeholders before retiring production.
