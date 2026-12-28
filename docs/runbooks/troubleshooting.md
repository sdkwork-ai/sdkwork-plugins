# Runbook — sdkwork-plugins 故障排查

先运行 `bin/doctor.sh --environment <env>` 收集聚合诊断结果，再按症状定位。

## 症状与处置

| 症状 | 检查 | 处置 |
| --- | --- | --- |
| `/healthz` 失败或连接拒绝 | 进程是否启动、监听端口与 `SDKWORK_PLUGINS_APPLICATION_PUBLIC_INGRESS_BIND` 是否一致 | 查看服务日志，确认 `bin/config.sh` 生成的运行配置，重启进程 |
| `/readyz` 返回非就绪 | PostgreSQL 连通性、数据库迁移是否完成 | 检查数据库连接环境变量与凭据文件，执行 `pnpm db:migrate` |
| 启动时报 schema drift | `database/` 基线或迁移与当前库不一致 | 确认部署版本匹配的迁移链，按前向迁移修复，禁止手工改表 |
| 接口返回 401/403 | IAM 配置、token 受众、权限码与角色绑定 | 检查 `etc/` 与 IAM 会话配置，确认 `plugins.*` 权限已授予 |
| 目录为空或缺少分类 | `tenant_id`/`organization_id` 作用域、目录状态、组织行遮蔽规则 | 核对登录作用域与后台记录状态，确认组织数据未跨作用域读取 |
| 插件上传失败 | `SDKWORK_PLUGINS_ARCHIVE_ROOT` 可写、Drive 空间可用 | 检查存储目录权限与 Drive 服务连通性 |
| 健康检查通过但列表超时 | 数据库连接池与慢查询 | 查看数据库日志与连接池配置，增加最大连接数或索引 |
