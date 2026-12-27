#!/usr/bin/env node
// The shared materializer emits `table_prefixes` for a multi-prefix root while
// DATABASE_FRAMEWORK_SPEC.md §6.2 requires `schema.yaml#table_prefix` to name
// the primary prefix. Keep the canonical singular key after materialization.
import fs from 'node:fs';
import path from 'node:path';

const root = process.cwd();
const manifestPath = path.join(root, 'database/database.manifest.json');
const schemaPath = path.join(root, 'database/contract/schema.yaml');
const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
const primary = Array.isArray(manifest.tablePrefixes)
  ? manifest.tablePrefixes[0]
  : manifest.tablePrefix;
if (typeof primary !== 'string' || primary.trim() === '') {
  throw new Error('database.manifest.json must declare a primary table prefix');
}
const schema = fs.readFileSync(schemaPath, 'utf8');
const normalized = schema.replace(/^table_prefixes:\n(?:  - [^\n]*\n)+/mu, `table_prefix: ${primary}\n`);
if (normalized === schema) {
  process.exit(0);
}
fs.writeFileSync(schemaPath, normalized);
