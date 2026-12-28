# Runbook — sdkwork-plugins backup and restore

PostgreSQL is the source of truth for Plugins. Plugin archives live under
`SDKWORK_PLUGINS_ARCHIVE_ROOT` or in Drive; images and category assets depend on Drive.
Backups must cover PostgreSQL and any non-Drive archive directory.

## 1. Backup

```bash
bin/backup.sh --environment <env>
```

Record the deployed version (`agent.app.config.json`) and migration version before backing
up. Retain the database snapshot and, when enabled, `SDKWORK_PLUGINS_ARCHIVE_ROOT`.

## 2. Verify

- Check backup file size and checksums.
- Restore into a temporary database and run `pnpm db:drift:check` to confirm schema parity.
- Spot-check row counts for `ai_plugin`, `ai_plugin_category`, and `ai_featured_shelf`.

## 3. Restore

1. Stop the application or put it into read-only mode.
2. Restore PostgreSQL into the target environment and restore the archive directory.
3. If the backup version is older, apply forward migrations with `pnpm db:migrate`.
4. Start the service, wait for `/readyz`, then run `bin/doctor.sh --environment <env>`.

Never repair a failed restore by deleting or rewinding migration history; fix forward.
