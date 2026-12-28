# Runbook — sdkwork-plugins 备份与恢复

数据库是 Plugins 的唯一事实来源；插件归档文件存放在 `SDKWORK_PLUGINS_ARCHIVE_ROOT`
或 Drive，图片与目录资源依赖 Drive。备份必须覆盖 PostgreSQL 与非 Drive 的归档目录。

## 1. 备份

```bash
bin/backup.sh --environment <env>
```

备份前确认当前部署版本（`agent.app.config.json`）与迁移版本，归档中保留数据库快照
和 `SDKWORK_PLUGINS_ARCHIVE_ROOT`（若启用）。

## 2. 校验

- 检查备份文件大小与校验和。
- 在临时数据库恢复并运行 `pnpm db:drift:check` 验证结构一致。
- 抽样核对 `ai_plugin`、`ai_plugin_category`、`ai_featured_shelf` 行数。

## 3. 恢复

1. 停止应用或将其置为只读。
2. 恢复 PostgreSQL 数据到目标环境，并恢复归档目录。
3. 若备份版本落后，按顺序执行 `pnpm db:migrate` 前向迁移。
4. 启动服务并等待 `/readyz` 就绪，再运行 `bin/doctor.sh --environment <env>`。

禁止通过删除或回滚迁移表来“修复”恢复失败；按前向迁移修复数据与结构差异。
