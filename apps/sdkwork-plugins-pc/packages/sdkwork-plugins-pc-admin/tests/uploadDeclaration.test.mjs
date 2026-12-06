import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';

import { PLUGIN_UPLOAD_DECLARATIONS } from '../src/sdk/uploadDeclaration.ts';

/**
 * The application upload declaration is authored once in
 * `apps/sdkwork-plugins-pc/specs/upload.declaration.json` and mirrored into
 * code (`DRIVE_SPEC.md` §18). A new upload slot that lands in only one of the
 * two places is exactly the drift the standard forbids, so the mirror is
 * asserted instead of trusted.
 */
test('the upload declaration mirror matches specs/upload.declaration.json', async () => {
  const raw = await readFile(
    new URL('../../../specs/upload.declaration.json', import.meta.url),
    'utf8',
  );
  const declaration = JSON.parse(raw);

  assert.equal(declaration.schemaVersion, 1);
  assert.equal(declaration.appId, 'sdkwork-plugins');
  assert.deepEqual(
    declaration.declarations,
    PLUGIN_UPLOAD_DECLARATIONS.map((entry) => ({ ...entry })),
  );
});

test('every declared upload slot is unique and image-shaped where expected', () => {
  const identities = PLUGIN_UPLOAD_DECLARATIONS.map(
    (entry) => `${entry.appResourceType}|${entry.scene}|${entry.uploadProfileCode}|${entry.source}`,
  );
  assert.equal(new Set(identities).size, identities.length);

  const catalogImage = PLUGIN_UPLOAD_DECLARATIONS.find(
    (entry) => entry.appResourceType === 'plugin.catalog_image',
  );
  assert.equal(catalogImage?.uploadProfileCode, 'image');
  assert.equal(catalogImage?.appResourceIdKind, 'entity');
  assert.equal(catalogImage?.scene, 'plugin-catalog-image');
  assert.equal(catalogImage?.retention, 'long_term');
});
