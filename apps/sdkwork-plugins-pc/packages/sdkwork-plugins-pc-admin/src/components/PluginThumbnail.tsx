import { useEffect, useState, type ReactNode } from 'react';

import type { PluginRecord } from '@sdkwork/plugins-backend-sdk';

import { isDirectImageUrl, pluginThumbnailReference } from '../pluginMedia';
import { createPluginCatalogImageUploadService } from '../services/pluginCatalogImageUploadService';

/**
 * Catalog thumbnail of one plugin row.
 *
 * The record stores image references that may be absolute `http(s)` URLs,
 * site-root relative paths, or stable `drive://` identities. The first two are
 * valid `<img src>` values; a Drive reference is resolved through the injected
 * upload service's bounded preview reader so an uploaded cover still renders.
 * When neither resolves the placeholder icon is shown.
 */
let cachedPreviewService: ReturnType<typeof createPluginCatalogImageUploadService> | null | undefined;

function previewService(): ReturnType<typeof createPluginCatalogImageUploadService> | null {
  if (cachedPreviewService === undefined) {
    try {
      cachedPreviewService = createPluginCatalogImageUploadService();
    } catch {
      // A host that never bound the Drive client still renders the list with
      // placeholders instead of crashing the page.
      cachedPreviewService = null;
    }
  }
  return cachedPreviewService;
}

export function PluginThumbnail({ record }: { record: PluginRecord }): ReactNode {
  const reference = pluginThumbnailReference(record);
  const [preview, setPreview] = useState<string | null>(() =>
    isDirectImageUrl(reference) ? reference : null,
  );

  useEffect(() => {
    if (reference === null) {
      setPreview(null);
      return;
    }
    if (isDirectImageUrl(reference)) {
      setPreview(reference);
      return;
    }
    const service = previewService();
    if (service === null) {
      setPreview(null);
      return;
    }
    let active = true;
    service
      .resolvePreview({ uri: reference })
      .then((url) => {
        if (active) setPreview(url);
      })
      .catch(() => {
        if (active) setPreview(null);
      });
    return () => {
      active = false;
    };
  }, [reference]);

  return (
    <span className="flex h-10 w-10 shrink-0 items-center justify-center overflow-hidden rounded-lg border border-slate-200 bg-slate-100 dark:border-zinc-700 dark:bg-zinc-800">
      {preview !== null ? (
        <img
          src={preview}
          alt=""
          loading="lazy"
          draggable={false}
          className="h-full w-full object-cover transition-transform duration-200 hover:scale-110"
        />
      ) : (
        <svg
          aria-hidden="true"
          viewBox="0 0 24 24"
          className="h-5 w-5 text-slate-400 dark:text-zinc-500"
          fill="none"
          stroke="currentColor"
          strokeWidth={1.8}
          strokeLinecap="round"
          strokeLinejoin="round"
        >
          <rect x="3" y="4" width="18" height="16" rx="2.5" />
          <circle cx="8.5" cy="9.5" r="1.6" />
          <path d="M21 15.5l-4.6-4.6a1.8 1.8 0 0 0-2.6 0L6 18.6" />
        </svg>
      )}
    </span>
  );
}
