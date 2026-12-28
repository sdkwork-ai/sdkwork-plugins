# Runbook — sdkwork-plugins troubleshooting

Run `bin/doctor.sh --environment <env>` first to collect aggregated diagnostics, then use
the symptom table below.

## Symptoms and actions

| Symptom | Check | Action |
| --- | --- | --- |
| `/healthz` fails or refuses connections | Process running, bind port matches `SDKWORK_PLUGINS_APPLICATION_PUBLIC_INGRESS_BIND` | Inspect service logs, confirm `bin/config.sh` output, restart the process |
| `/readyz` is not ready | PostgreSQL reachability and migration completion | Check database connection env and secret files, run `pnpm db:migrate` |
| Startup reports schema drift | `database/` baseline or migrations differ from the live schema | Deploy the matching migration chain; fix forward, never patch tables by hand |
| API returns 401/403 | IAM settings, token audience, permission codes, role bindings | Check `etc/` and IAM session configuration; confirm `plugins.*` grants |
| Catalog is empty or missing categories | `tenant_id`/`organization_id` scope, category status, organization shadowing | Verify login scope and record status; ensure reads stay within scope |
| Plugin upload fails | `SDKWORK_PLUGINS_ARCHIVE_ROOT` writable, Drive space available | Check storage directory permissions and Drive connectivity |
| Health passes but list requests time out | Connection pool and slow queries | Inspect database logs and pool limits; tune connections or indexes |
