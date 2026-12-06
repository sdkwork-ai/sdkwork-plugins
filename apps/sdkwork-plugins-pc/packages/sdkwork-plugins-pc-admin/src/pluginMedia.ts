import type { DriveUploadImageValue } from '@sdkwork/drive-upload-image-core';
import type { PluginMarketplaceMetadata } from '@sdkwork/plugins-backend-sdk';

/**
 * Plugin catalog image model shared by the management list and the editor.
 *
 * A plugin record exposes images through three writable slots:
 *
 * - `iconUrl` — the card cover (primary cover field, always written);
 * - `featuredImageUrl` — the featured-placement hero image;
 * - `marketplaceMetadata.screenshots` — the gallery, writable only when the
 *   record already carries curated registry metadata.
 *
 * A locally authored plugin has no registry metadata (the wire contract
 * requires a registry identity), and no command exposes `PluginRecord.media`.
 * Its gallery therefore lands in the free-form `manifest.catalogMedia` block —
 * the only writable JSON slot left on the record — with the shape
 * `{ cover?: string; screenshots?: string[] }`. Reads prefer the curated
 * metadata and fall back to that block, so both plugin kinds render and edit
 * images through one model.
 *
 * Every reference may be an absolute `http(s)` URL, a site-root relative path,
 * or a canonical `drive://spaces/{spaceId}/nodes/{nodeId}` value. A Drive
 * reference is a stable identity, not a renderable address: it needs the Drive
 * client to mint a preview, so the list falls back to a placeholder instead of
 * feeding it to an `<img>`.
 */

/** Upper bound of the screenshot gallery in the editor. */
export const MAX_PLUGIN_SCREENSHOTS = 8;

/** Manifest key that carries the gallery of a metadata-less plugin. */
export const PLUGIN_CATALOG_MEDIA_MANIFEST_KEY = 'catalogMedia';

/** Unified catalog media projection of one plugin. */
export interface PluginCatalogMedia {
  /** Card cover reference; empty when the plugin has none. */
  cover: string;
  /** Normalized screenshot references, in display order. */
  screenshots: string[];
}

/**
 * The subset of a plugin record the image model needs.
 *
 * It is declared structurally instead of importing `PluginRecord` so the
 * helpers can be unit-tested with plain objects and stay independent of the
 * generated SDK surface at runtime.
 */
export interface PluginImageSource {
  iconUrl?: string | null;
  featuredImageUrl?: string | null;
  manifest?: Record<string, unknown> | null;
  marketplaceMetadata?: PluginMarketplaceMetadata;
}

/**
 * Result of persisting an edited image set.
 *
 * `iconUrl` is the cover value the record stores; `marketplaceMetadata` is
 * present only for a curated record (merged gallery), and `manifest` is the
 * merged manifest for a metadata-less record (or the untouched manifest when
 * the gallery went to metadata).
 */
export interface PluginCatalogMediaWrite {
  iconUrl: string;
  manifest: Record<string, unknown>;
  marketplaceMetadata?: PluginMarketplaceMetadata;
}

function trimmed(value: string | null | undefined): string {
  return typeof value === 'string' ? value.trim() : '';
}

function normalizedGallery(values: unknown): string[] {
  if (!Array.isArray(values)) return [];
  return values
    .filter((entry): entry is string => typeof entry === 'string')
    .map((entry) => entry.trim())
    .filter((entry) => entry !== '');
}

/**
 * True when the value can be used directly as an `<img src>`.
 *
 * Only absolute `http(s)` URLs and site-root relative paths qualify. Drive
 * references, `data:`/`blob:` previews produced at upload time, and
 * protocol-relative `//host/...` values are not persisted presentation state,
 * so they are not treated as renderable here.
 */
export function isDirectImageUrl(value: string | null | undefined): boolean {
  const url = trimmed(value);
  if (url === '' || url.startsWith('//')) return false;
  if (url.startsWith('/')) return true;
  return /^https?:\/\//iu.test(url);
}

/** Curated (marketplace metadata) screenshot references of a record. */
export function pluginScreenshotUrls(source: PluginImageSource): string[] {
  return normalizedGallery(source.marketplaceMetadata?.screenshots);
}

/**
 * Reads the `manifest.catalogMedia` fallback block of a metadata-less plugin.
 *
 * The manifest is free-form JSON, so every value is defensively re-validated;
 * a malformed block reads as an empty media projection rather than throwing.
 */
export function readPluginManifestMedia(
  manifest: Record<string, unknown> | null | undefined,
): PluginCatalogMedia {
  const raw = manifest?.[PLUGIN_CATALOG_MEDIA_MANIFEST_KEY];
  if (raw === null || typeof raw !== 'object' || Array.isArray(raw)) {
    return { cover: '', screenshots: [] };
  }
  const block = raw as { cover?: unknown; screenshots?: unknown };
  return {
    cover: typeof block.cover === 'string' ? block.cover.trim() : '',
    screenshots: normalizedGallery(block.screenshots),
  };
}

/**
 * Unified media projection of a record.
 *
 * Screenshots come from the curated marketplace metadata when present and from
 * `manifest.catalogMedia` otherwise. The cover prefers the plugin `iconUrl`,
 * then the featured hero, then the manifest cover, matching how the list has
 * always chosen a thumbnail.
 */
export function readPluginCatalogMedia(source: PluginImageSource): PluginCatalogMedia {
  const manifestMedia = readPluginManifestMedia(source.manifest);
  const metadata = source.marketplaceMetadata;
  const screenshots =
    metadata !== undefined && metadata !== null
      ? pluginScreenshotUrls(source)
      : manifestMedia.screenshots;
  return {
    cover: trimmed(source.iconUrl) || trimmed(source.featuredImageUrl) || manifestMedia.cover,
    screenshots,
  };
}

/** Screenshot count shown as a badge next to the plugin name. */
export function pluginScreenshotCount(source: PluginImageSource): number {
  return readPluginCatalogMedia(source).screenshots.length;
}

/**
 * Thumbnail address for a list row.
 *
 * Priority is the unified cover, then the first screenshot. A value that
 * cannot be rendered directly (a Drive URI) is skipped so the row shows the
 * first usable image instead of a broken `<img>`; when nothing is usable the
 * caller renders the placeholder.
 */
export function pluginThumbnailUrl(source: PluginImageSource): string | null {
  const media = readPluginCatalogMedia(source);
  for (const candidate of [media.cover, ...media.screenshots]) {
    if (isDirectImageUrl(candidate)) return trimmed(candidate);
  }
  return null;
}

/**
 * First persisted image reference of a row, regardless of whether it can be
 * used directly as an `<img src>`.
 *
 * The list resolves a non-direct reference (a Drive URI) through the upload
 * service's preview reader, so an uploaded cover still renders instead of
 * falling back to the placeholder.
 */
export function pluginThumbnailReference(source: PluginImageSource): string | null {
  const media = readPluginCatalogMedia(source);
  for (const candidate of [media.cover, ...media.screenshots]) {
    const trimmedCandidate = trimmed(candidate);
    if (trimmedCandidate !== '') return trimmedCandidate;
  }
  return null;
}

/** True when the requested gallery differs from the stored one. */
export function screenshotsChanged(
  source: PluginImageSource | null,
  screenshots: readonly string[],
): boolean {
  const current = source ? readPluginCatalogMedia(source).screenshots : [];
  return (
    current.length !== screenshots.length ||
    current.some((uri, index) => uri !== screenshots[index])
  );
}

/**
 * Writes an edited image set back onto the record shape.
 *
 * A curated record merges the gallery into its marketplace metadata, field by
 * field, so registry identity and descriptive fields (`provider`,
 * `catalogUrl`, `categories`, `raw`, ...) survive. A metadata-less record
 * merges `manifest.catalogMedia` into the supplied manifest instead, leaving
 * every other manifest key untouched; clearing both values removes the block.
 *
 * `iconUrl` stays the primary cover field for both kinds. `manifest` defaults
 * to the record manifest and may be the operator's edited manifest draft.
 */
export function writePluginCatalogMedia(
  source: PluginImageSource,
  media: PluginCatalogMedia,
  manifest: Record<string, unknown> = source.manifest ?? {},
): PluginCatalogMediaWrite {
  const cover = trimmed(media.cover);
  // `iconUrl` is rendered directly by the public storefront, so a Drive
  // identity must never land there (it is not an `<img src>`); the Drive cover
  // stays in the admin catalog media projection instead.
  const publicCover = isDirectImageUrl(cover) ? cover : '';
  const screenshots = normalizedGallery(media.screenshots);
  const base = source.marketplaceMetadata;
  if (base !== undefined && base !== null) {
    return {
      iconUrl: publicCover,
      manifest,
      marketplaceMetadata: { ...base, screenshots },
    };
  }
  const nextManifest: Record<string, unknown> = { ...manifest };
  if (cover === '' && screenshots.length === 0) {
    delete nextManifest[PLUGIN_CATALOG_MEDIA_MANIFEST_KEY];
  } else {
    nextManifest[PLUGIN_CATALOG_MEDIA_MANIFEST_KEY] = {
      ...(cover === '' ? {} : { cover }),
      screenshots,
    };
  }
  return { iconUrl: publicCover, manifest: nextManifest };
}

/** Stored image reference -> the value contract of the shared upload fields. */
export function toDriveUploadImageValue(uri: string): DriveUploadImageValue | null {
  const reference = uri.trim();
  if (reference === '') return null;
  return {
    uri: reference,
    source: reference.startsWith('drive://') ? 'drive' : 'external',
  };
}

/** Uploaded values -> the persisted image references, in display order. */
export function toImageUris(values: readonly DriveUploadImageValue[]): string[] {
  return values.map((value) => value.uri).filter((uri) => uri.trim() !== '');
}
