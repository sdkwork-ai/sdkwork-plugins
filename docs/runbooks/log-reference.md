# Runbook — sdkwork-plugins 日志参考

日志以结构化 JSON 或框架 tracing 行输出；请求日志包含 `traceId`，数据库中成功响应也
携带同一 `traceId`。

## 健康日志特征

| 事件 | 特征 | 含义 |
| --- | --- | --- |
| 进程启动 | 监听地址、`application public ingress`、迁移版本 | 启动流程正常 |
| 健康探测 | `GET /healthz` 200 | 进程存活 |
| 就绪探测 | `GET /readyz` 200 | 数据库连接与迁移就绪 |
| 请求完成 | `traceId`、HTTP 状态码、耗时 | 请求处理完成 |

## 常见失败签名

| 签名 | 可能原因 | 处置 |
| --- | --- | --- |
| `database connection refused` / `pool timed out` | 数据库不可达或连接池耗尽 | 检查数据库地址、凭据与连接池配置 |
| `schema drift detected` | 部署版本与数据库迁移不匹配 | 执行匹配的迁移链 |
| `401` / `403` / `ProblemDetail` `40304` | 认证失败或租户/组织作用域不匹配 | 检查 IAM 配置与登录作用域 |
| `413` / `archive too large` | 上传归档超过限制 | 调整上传大小或规范打包 |
| `zip slip` / `invalid archive` | 归档路径或结构不安全 | 拒绝该归档并要求重新打包 |

日志中不得记录访问令牌、密码或数据库凭据。
