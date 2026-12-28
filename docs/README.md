# SDKWork Plugins Documentation

## Audience Routing

| I am… | Read first | Then read |
| --- | --- | --- |
| Product or business | [product/prd/PRD.md](product/prd/PRD.md) | [product/prd/](product/prd/) |
| Architect | [architecture/tech/TECH_ARCHITECTURE.md](architecture/tech/TECH_ARCHITECTURE.md) | repository `apis/` and `crates/` |
| Operator | [runbooks/README.md](runbooks/README.md) | `etc/` and `bin/` |
| Integrator | [../apis/README.md](../apis/README.md) | `sdks/` and `apps/sdkwork-plugins-pc/` |
| Agent | [../AGENTS.md](../AGENTS.md) | [INDEX.yaml](INDEX.yaml) |

## Canon Documents

| Document | Path |
| --- | --- |
| Product PRD | [product/prd/PRD.md](product/prd/PRD.md) |
| Technical architecture | [architecture/tech/TECH_ARCHITECTURE.md](architecture/tech/TECH_ARCHITECTURE.md) |

## Guides

- [featured-curation.md](featured-curation.md) — the featured shelf store, its catalog and
  admin routes, the rendering module it composes, and the legacy record-level fallback.
- [runbooks/README.md](runbooks/README.md) — deploy, troubleshooting, backup-restore, and
  log-reference runbooks.

## Related Specs

- `../sdkwork-specs/DOCUMENTATION_SPEC.md`
- `../sdkwork-specs/SDKWORK_WORKSPACE_SPEC.md`
- `../sdkwork-specs/REQUIREMENTS_SPEC.md`
- `../sdkwork-specs/ARCHITECTURE_DECISION_SPEC.md`

## Verification

```bash
node ../sdkwork-specs/tools/check-repository-docs-standard.mjs --root .
```
