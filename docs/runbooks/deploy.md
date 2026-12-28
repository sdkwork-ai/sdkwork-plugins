# Runbook — sdkwork-plugins 部署 / 升级 / 回滚

适用环境：`development|test|staging|demo|production`。操作统一通过 `bin/` 标准入口执行，
镜像引用为 `registry.sdkwork.com/apps/sdkwork-plugins-standalone:<version>`（版本取自
`agent.app.config.json` 的 `release.currentVersion`）。

## 1. 构建与校验

```bash
pnpm run check
pnpm run typecheck
cargo test --workspace
bin/apps-build.sh --environment production
```

## 2. 部署

```bash
bin/apps-deploy.sh --environment <development|test|staging|demo|production>
bin/docker-image.sh build
bin/docker-deploy.sh install --environment production --yes
```

部署后等待 `/healthz` 健康门禁通过；`/readyz` 反映 PostgreSQL 就绪状态。数据库迁移
通过 `pnpm db:migrate` 或部署配置中的迁移步骤执行，迁移是前向的。

## 3. 升级

```bash
bin/apps-deploy.sh --environment staging
bin/docker-deploy.sh upgrade --environment staging --image-tag <version>
```

staging/demo/production 环境升级前应先生成数据库备份（见 `backup-restore.md`）。

## 4. 验证

```bash
bin/doctor.sh --environment staging
bin/docker-deploy.sh status --environment staging
```

## 5. 回滚与下线

回滚前确认目标版本镜像和迁移兼容性；跨不兼容 schema 只能通过数据恢复回退。历史状态以
部署台账 `release-state/<env>/ledger.jsonl` 为准。

```bash
bin/docker-deploy.sh rollback --environment staging --to <previous-version>
bin/docker-deploy.sh down --environment staging
```

生产环境下线前必须先备份并确认业务方停机窗口。
