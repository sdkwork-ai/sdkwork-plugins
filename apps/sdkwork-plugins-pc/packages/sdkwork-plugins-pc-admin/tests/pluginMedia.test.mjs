import assert from 'node:assert/strict';
import test from 'node:test';

import {
  isDirectImageUrl,
  MAX_PLUGIN_SCREENSHOTS,
  pluginScreenshotCount,
  pluginThumbnailUrl,
  readPluginCatalogMedia,
  readPluginManifestMedia,
  screenshotsChanged,
  toDriveUploadImageValue,
  toImageUris,
  writePluginCatalogMedia,
} from '../src/pluginMedia.ts';

const DRIVE_ICON = 'drive://spaces/7/nodes/42';
const HTTPS_ICON = 'https://cdn.example.com/plugins/web-search.png';
const CATALOG_IDENTITY = {
  provider: 'dsh-market',
  catalogUrl: 'https://github.com/a/b',
};

test('renders only absolute http(s) URLs and site-root relative paths', () => {
  assert.equal(isDirectImageUrl('https://cdn.example.com/a.png'), true);
  assert.equal(isDirectImageUrl('http://cdn.example.com/a.png'), true);
  assert.equal(isDirectImageUrl('/images/a.png'), true);
  assert.equal(isDirectImageUrl('  https://cdn.example.com/a.png  '), true);
  // A Drive reference is an identity, not an address.
  assert.equal(isDirectImageUrl(DRIVE_ICON), false);
  // Protocol-relative, data, blob and bare paths are not persisted addresses.
  assert.equal(isDirectImageUrl('//cdn.example.com/a.png'), false);
  assert.equal(isDirectImageUrl('data:image/png;base64,AAAA'), false);
  assert.equal(isDirectImageUrl('images/a.png'), false);
  assert.equal(isDirectImageUrl(''), false);
  assert.equal(isDirectImageUrl(null), false);
  assert.equal(isDirectImageUrl(undefined), false);
});

test('a curated record reads its gallery from the marketplace metadata', () => {
  const record = {
    iconUrl: HTTPS_ICON,
    featuredImageUrl: 'https://cdn.example.com/hero.png',
    manifest: { name: 'web-search' },
    marketplaceMetadata: {
      ...CATALOG_IDENTITY,
      screenshots: [' https://cdn.example.com/1.png ', '', DRIVE_ICON],
    },
  };
  assert.deepEqual(readPluginCatalogMedia(record), {
    cover: HTTPS_ICON,
    screenshots: ['https://cdn.example.com/1.png', DRIVE_ICON],
  });
  assert.equal(pluginScreenshotCount(record), 2);
  // Curated metadata wins over a stale manifest block.
  assert.deepEqual(
    readPluginCatalogMedia({
      ...record,
      manifest: { catalogMedia: { cover: '/old.png', screenshots: ['/old-shot.png'] } },
    }).screenshots,
    ['https://cdn.example.com/1.png', DRIVE_ICON],
  );
});

test('the cover falls back to the featured hero when the icon is empty', () => {
  assert.deepEqual(
    readPluginCatalogMedia({
      iconUrl: '',
      featuredImageUrl: 'https://cdn.example.com/hero.png',
    }),
    { cover: 'https://cdn.example.com/hero.png', screenshots: [] },
  );
});

test('a metadata-less record reads the manifest catalogMedia block', () => {
  const record = {
    iconUrl: '',
    featuredImageUrl: '',
    manifest: {
      name: 'local-plugin',
      catalogMedia: {
        cover: 'https://cdn.example.com/cover.png',
        screenshots: ['https://cdn.example.com/1.png', DRIVE_ICON],
      },
    },
  };
  assert.deepEqual(readPluginCatalogMedia(record), {
    cover: 'https://cdn.example.com/cover.png',
    screenshots: ['https://cdn.example.com/1.png', DRIVE_ICON],
  });
  // The plugin icon stays the primary cover when it exists.
  assert.equal(
    readPluginCatalogMedia({ ...record, iconUrl: HTTPS_ICON }).cover,
    HTTPS_ICON,
  );
  assert.equal(pluginScreenshotCount(record), 2);
});

test('a malformed manifest catalogMedia block reads as empty', () => {
  assert.deepEqual(readPluginManifestMedia(undefined), { cover: '', screenshots: [] });
  assert.deepEqual(readPluginManifestMedia({ catalogMedia: null }), { cover: '', screenshots: [] });
  assert.deepEqual(readPluginManifestMedia({ catalogMedia: 'nope' }), { cover: '', screenshots: [] });
  assert.deepEqual(readPluginManifestMedia({ catalogMedia: { cover: 7, screenshots: [1, null] } }), {
    cover: '',
    screenshots: [],
  });
});

test('the list thumbnail prefers the cover and skips Drive references', () => {
  assert.equal(pluginThumbnailUrl({ iconUrl: HTTPS_ICON }), HTTPS_ICON);
  assert.equal(
    pluginThumbnailUrl({
      iconUrl: DRIVE_ICON,
      marketplaceMetadata: { ...CATALOG_IDENTITY, screenshots: ['https://cdn.example.com/shot.png'] },
    }),
    'https://cdn.example.com/shot.png',
  );
  assert.equal(
    pluginThumbnailUrl({
      iconUrl: '/images/icon.png',
      marketplaceMetadata: { ...CATALOG_IDENTITY, screenshots: ['https://cdn.example.com/shot.png'] },
    }),
    '/images/icon.png',
  );
  assert.equal(
    pluginThumbnailUrl({
      iconUrl: null,
      marketplaceMetadata: { ...CATALOG_IDENTITY, screenshots: [DRIVE_ICON] },
    }),
    null,
  );
  // A locally authored plugin renders from manifest.catalogMedia too.
  assert.equal(
    pluginThumbnailUrl({
      manifest: { catalogMedia: { screenshots: ['https://cdn.example.com/manifest-shot.png'] } },
    }),
    'https://cdn.example.com/manifest-shot.png',
  );
  assert.equal(pluginThumbnailUrl({ iconUrl: DRIVE_ICON }), null);
  assert.equal(pluginThumbnailUrl({ iconUrl: null }), null);
});

test('the gallery bound is shared and manifest-backed plugins expose it', () => {
  assert.equal(MAX_PLUGIN_SCREENSHOTS, 8);
  // The gallery is available for every record kind; the storage slot differs.
  assert.deepEqual(
    readPluginCatalogMedia({ manifest: { catalogMedia: { screenshots: ['/1.png'] } } }).screenshots,
    ['/1.png'],
  );
});

test('change detection follows the same storage priority as the read', () => {
  const curated = {
    marketplaceMetadata: { ...CATALOG_IDENTITY, screenshots: ['https://cdn.example.com/1.png'] },
    manifest: { catalogMedia: { screenshots: ['/manifest.png'] } },
  };
  assert.equal(screenshotsChanged(curated, ['https://cdn.example.com/1.png']), false);
  assert.equal(screenshotsChanged(curated, ['/manifest.png']), true);

  const local = { manifest: { catalogMedia: { screenshots: ['/1.png', '/2.png'] } } };
  assert.equal(screenshotsChanged(local, ['/1.png', '/2.png']), false);
  assert.equal(screenshotsChanged(local, ['/1.png']), true);
  assert.equal(screenshotsChanged(local, []), true);
  assert.equal(screenshotsChanged(null, []), false);
});

test('writing a curated record merges the gallery and keeps every registry field', () => {
  const record = {
    iconUrl: '',
    manifest: { name: 'imported' },
    marketplaceMetadata: {
      ...CATALOG_IDENTITY,
      pageUrl: 'https://awesome-dsh-plugin.com/a/b',
      categories: ['search'],
      raw: { upstream: true },
      screenshots: ['https://cdn.example.com/old.png'],
    },
  };
  const write = writePluginCatalogMedia(record, {
    cover: 'https://cdn.example.com/cover.png',
    screenshots: ['https://cdn.example.com/new.png'],
  });
  assert.equal(write.iconUrl, 'https://cdn.example.com/cover.png');
  assert.deepEqual(write.marketplaceMetadata, {
    ...CATALOG_IDENTITY,
    pageUrl: 'https://awesome-dsh-plugin.com/a/b',
    categories: ['search'],
    raw: { upstream: true },
    screenshots: ['https://cdn.example.com/new.png'],
  });
  // The manifest is never touched for a curated record.
  assert.deepEqual(write.manifest, { name: 'imported' });
  // The source projection is not mutated.
  assert.deepEqual(record.marketplaceMetadata.screenshots, ['https://cdn.example.com/old.png']);

  const readBack = readPluginCatalogMedia({
    iconUrl: write.iconUrl,
    manifest: write.manifest,
    marketplaceMetadata: write.marketplaceMetadata,
  });
  assert.deepEqual(readBack, {
    cover: 'https://cdn.example.com/cover.png',
    screenshots: ['https://cdn.example.com/new.png'],
  });
});

test('writing a metadata-less record lands in manifest.catalogMedia and round-trips', () => {
  const record = {
    iconUrl: '',
    featuredImageUrl: '',
    manifest: { name: 'local-plugin', permissions: ['network'] },
  };
  const media = {
    cover: 'https://cdn.example.com/cover.png',
    screenshots: ['https://cdn.example.com/1.png', DRIVE_ICON],
  };
  const write = writePluginCatalogMedia(record, media, record.manifest);
  assert.equal(write.iconUrl, 'https://cdn.example.com/cover.png');
  assert.equal(write.marketplaceMetadata, undefined);
  assert.deepEqual(write.manifest, {
    name: 'local-plugin',
    permissions: ['network'],
    catalogMedia: {
      cover: 'https://cdn.example.com/cover.png',
      screenshots: ['https://cdn.example.com/1.png', DRIVE_ICON],
    },
  });
  // The stored manifest input is not mutated.
  assert.deepEqual(record.manifest, { name: 'local-plugin', permissions: ['network'] });

  const readBack = readPluginCatalogMedia({
    iconUrl: write.iconUrl,
    featuredImageUrl: '',
    manifest: write.manifest,
  });
  assert.deepEqual(readBack, media);
});

test('clearing both values removes the manifest catalogMedia block', () => {
  const record = {
    manifest: {
      name: 'local-plugin',
      catalogMedia: { cover: '/old.png', screenshots: ['/old-shot.png'] },
    },
  };
  const write = writePluginCatalogMedia(record, { cover: '', screenshots: [] });
  assert.deepEqual(write.manifest, { name: 'local-plugin' });
  assert.equal(write.iconUrl, '');
});

test('the operator manifest draft is the merge base and survives the write', () => {
  const record = {
    manifest: { name: 'local-plugin' },
  };
  const draft = { name: 'renamed', description: 'edited in the drawer' };
  const write = writePluginCatalogMedia(
    record,
    { cover: '', screenshots: ['/shot.png'] },
    draft,
  );
  assert.deepEqual(write.manifest, {
    name: 'renamed',
    description: 'edited in the drawer',
    catalogMedia: { screenshots: ['/shot.png'] },
  });
  // The draft object itself is not mutated.
  assert.deepEqual(draft, { name: 'renamed', description: 'edited in the drawer' });
});

test('stored references map to upload values and back', () => {
  assert.deepEqual(toDriveUploadImageValue(HTTPS_ICON), {
    uri: HTTPS_ICON,
    source: 'external',
  });
  assert.deepEqual(toDriveUploadImageValue(DRIVE_ICON), {
    uri: DRIVE_ICON,
    source: 'drive',
  });
  assert.equal(toDriveUploadImageValue('   '), null);
  assert.deepEqual(
    toImageUris([
      { uri: HTTPS_ICON, source: 'external' },
      { uri: DRIVE_ICON, source: 'drive' },
    ]),
    [HTTPS_ICON, DRIVE_ICON],
  );
});
