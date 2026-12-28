# Runbook — sdkwork-plugins log reference

Logs are emitted as structured JSON or framework tracing lines. Request logs carry a
`traceId`, and success responses carry the same `traceId`.

## Healthy log signatures

| Event | Signature | Meaning |
| --- | --- | --- |
| Process start | Bind address, `application public ingress`, migration version | Normal startup |
| Liveness probe | `GET /healthz` 200 | Process alive |
| Readiness probe | `GET /readyz` 200 | Database and migrations ready |
| Request completion | `traceId`, HTTP status, duration | Request finished |

## Common failure markers

| Signature | Likely cause | Action |
| --- | --- | --- |
| `database connection refused` / `pool timed out` | Database unreachable or pool exhausted | Check address, credentials, pool limits |
| `schema drift detected` | Deployed version and migrations disagree | Apply the matching migration chain |
| `401` / `403` / `ProblemDetail` `40304` | Auth failure or tenant/organization scope mismatch | Check IAM configuration and login scope |
| `413` / `archive too large` | Uploaded archive exceeds the limit | Adjust the limit or repackage |
| `zip slip` / `invalid archive` | Unsafe archive path or structure | Reject the archive and request a safe package |

Logs must never contain access tokens, passwords, or database credentials.
