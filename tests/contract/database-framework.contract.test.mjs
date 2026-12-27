#!/usr/bin/env node
import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { validateDatabaseFramework } from '../../../sdkwork-specs/tools/check-database-framework-standard.mjs';

const sourcePath = fileURLToPath(import.meta.url).replaceAll('\\', '/');
const isTemplateSource = sourcePath.endsWith('/sdkwork-specs/templates/tests/database-framework.contract.test.mjs');

test('database framework contract', { skip: isTemplateSource && 'template source is not an application root' }, () => {
  const result = validateDatabaseFramework(process.cwd());
  assert.equal(result.skipped, false, 'application must own database/');
  assert.equal(result.ok, true, `database framework validation failed: ${result.failures.join('; ')}`);
});

test('plugins contract registers every owned table with its multi-tenant scope class', () => {
  const manifest = JSON.parse(fs.readFileSync('database/database.manifest.json', 'utf8'));
  const registry = JSON.parse(fs.readFileSync('database/contract/table-registry.json', 'utf8'));
  const schema = fs.readFileSync('database/contract/schema.yaml', 'utf8');
  const required = manifest.readiness.requiredTables;
  assert.deepEqual(
    registry.tables.map((entry) => entry.table_name).sort(),
    [...required].sort(),
    'table-registry must register every readiness table',
  );
  const schemaTables = [...schema.matchAll(/^  - name: ([a-z0-9_]+)$/gmu)].map((match) => match[1]).sort();
  assert.deepEqual(schemaTables, [...required].sort(), 'schema.yaml must list every readiness table');
  for (const entry of registry.tables) {
    assert.match(entry.scope_class ?? '', /^(?:organization_scoped|tenant_global|platform_global)$/u);
    assert.ok(entry.scope_columns.length > 0, `${entry.table_name} must declare scope columns`);
  }
  assert.equal(
    registry.tables.find((entry) => entry.table_name === 'plugin_catalog_state')?.scope_class,
    'tenant_global',
  );
  assert.match(schema, /^table_prefix: ai_plugin$/mu);
});
