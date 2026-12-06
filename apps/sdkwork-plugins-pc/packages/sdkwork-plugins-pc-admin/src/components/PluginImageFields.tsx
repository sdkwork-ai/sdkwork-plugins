import { useEffect, useMemo, useRef, useState } from 'react';

import {
  DriveUploadImageController,
  type DriveUploadImageCopy,
  type DriveUploadImageService,
  type DriveUploadImageValue,
} from '@sdkwork/drive-upload-image-core';
import {
  DriveUploadImage,
  DriveUploadImageList,
  useDriveUploadImageSnapshot,
} from 'sdkwork-drive-pc-upload-image';

import { usePluginsAdminCopy } from '../copy/pluginsAdminCopy';
import {
  MAX_PLUGIN_SCREENSHOTS,
  toDriveUploadImageValue,
  toImageUris,
} from '../pluginMedia';

/** The three catalog image slots of one plugin editor. */
export interface PluginImageDraft {
  iconUrl: string;
  featuredImageUrl: string;
  screenshots: string[];
}

export interface PluginImageFieldsProps {
  value: PluginImageDraft;
  onChange: (next: PluginImageDraft) => void;
  /** Built by the service layer, never by the component. */
  service: DriveUploadImageService;
  /**
   * Drive entity anchor for uploads. `null` while the plugin does not exist
   * yet (create mode), which keeps every slot read-only until it does.
   */
  appResourceId: string | null;
  disabled?: boolean;
  /** Reports aggregate upload activity so the drawer can gate its submit. */
  onUploadingChange?: (uploading: boolean) => void;
}

/**
 * Catalog image editor: the card cover, the featured hero and the screenshot
 * gallery.
 *
 * The three fields are the plugin record's persisted image slots
 * (`iconUrl`, `featuredImageUrl`, and the gallery written by
 * `writePluginCatalogMedia`); uploads go through the injected
 * `DriveUploadImageService` and are anchored to the existing plugin entity
 * (`DRIVE_SPEC.md` §18.3). A plugin that does not exist yet renders the slots
 * disabled with the reason instead of uploading media that could never be
 * saved; once it exists, every slot is editable.
 *
 * The gallery controller is created here rather than inside the list shell so
 * the drawer can observe `isUploading` and refuse to submit while an upload is
 * still in flight — otherwise a save would persist the pre-upload gallery.
 */
export function PluginImageFields({
  value,
  onChange,
  service,
  appResourceId,
  disabled = false,
  onUploadingChange,
}: PluginImageFieldsProps) {
  const copy = usePluginsAdminCopy();
  const imagesCopy = copy.pluginForm.images;
  const createMode = appResourceId === null;

  const valueRef = useRef(value);
  valueRef.current = value;
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;
  const appResourceIdRef = useRef(appResourceId);
  appResourceIdRef.current = appResourceId;
  /**
   * Latest draft, updated synchronously by every slot before the parent's
   * state commit. Two uploads that settle in the same React batch would
   * otherwise each spread the same committed draft and the second slot would
   * erase the first one's change.
   */
  const updateRef = useRef<(patch: Partial<PluginImageDraft>) => void>(() => {});
  updateRef.current = (patch) => {
    const next = { ...valueRef.current, ...patch };
    valueRef.current = next;
    onChangeRef.current(next);
  };

  const [coverUploading, setCoverUploading] = useState(false);
  const [featuredUploading, setFeaturedUploading] = useState(false);

  const [screenshotsController] = useState(
    () =>
      new DriveUploadImageController({
        service,
        maxFiles: MAX_PLUGIN_SCREENSHOTS,
        replaceOnMax: false,
        resolveAppResourceId: () => appResourceIdRef.current,
        onUploaded: (values) => {
          updateRef.current({ screenshots: toImageUris(values) });
        },
      }),
  );
  const screenshotsSnapshot = useDriveUploadImageSnapshot(screenshotsController);

  // Deferred destruction mirrors the shared controller hook: React
  // StrictMode mounts, destroys and remounts while keeping state, so a
  // synchronous destroy in the cleanup would leave the remounted tree with a
  // dead controller.
  const destroyTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => {
    if (destroyTimer.current !== null) {
      clearTimeout(destroyTimer.current);
      destroyTimer.current = null;
    }
    return () => {
      destroyTimer.current = setTimeout(() => {
        destroyTimer.current = null;
        screenshotsController.destroy();
      }, 0);
    };
  }, [screenshotsController]);

  const uploading =
    coverUploading || featuredUploading || screenshotsSnapshot.isUploading;
  const onUploadingChangeRef = useRef(onUploadingChange);
  onUploadingChangeRef.current = onUploadingChange;
  useEffect(() => {
    onUploadingChangeRef.current?.(uploading);
  }, [uploading]);

  const coverValue = useMemo(() => toDriveUploadImageValue(value.iconUrl), [value.iconUrl]);
  const featuredValue = useMemo(
    () => toDriveUploadImageValue(value.featuredImageUrl),
    [value.featuredImageUrl],
  );
  const screenshotValues = useMemo<DriveUploadImageValue[]>(
    () =>
      value.screenshots
        .map((uri) => toDriveUploadImageValue(uri))
        .filter((entry): entry is DriveUploadImageValue => entry !== null),
    [value.screenshots],
  );

  const uploadCopy: DriveUploadImageCopy = imagesCopy.upload;
  const slotsDisabled = disabled || createMode;

  return (
    <div className="grid gap-4">
      {createMode ? (
        <p className="text-xs text-zinc-400">{imagesCopy.createHint}</p>
      ) : null}
      <div className="grid gap-4 sm:grid-cols-2">
        <div className="grid gap-1.5">
          <span className="text-sm font-medium text-zinc-300">
            {copy.pluginForm.fields.cover}
          </span>
          <DriveUploadImage
            service={service}
            value={coverValue}
            onChange={(next) => updateRef.current({ iconUrl: next?.uri ?? '' })}
            appResourceId={appResourceId ?? undefined}
            shape="rounded"
            sizePx={72}
            disabled={slotsDisabled}
            copy={uploadCopy}
            onUploadingChange={setCoverUploading}
          />
          <span className="text-xs text-zinc-500">{imagesCopy.coverHint}</span>
        </div>
        <div className="grid gap-1.5">
          <span className="text-sm font-medium text-zinc-300">
            {copy.pluginForm.fields.featuredImage}
          </span>
          <DriveUploadImage
            service={service}
            value={featuredValue}
            onChange={(next) => updateRef.current({ featuredImageUrl: next?.uri ?? '' })}
            appResourceId={appResourceId ?? undefined}
            shape="rounded"
            sizePx={72}
            disabled={slotsDisabled}
            copy={uploadCopy}
            onUploadingChange={setFeaturedUploading}
          />
          <span className="text-xs text-zinc-500">{imagesCopy.featuredHint}</span>
        </div>
      </div>
      <div className="grid gap-1.5">
        <span className="text-sm font-medium text-zinc-300">
          {copy.pluginForm.fields.screenshots}
        </span>
        <DriveUploadImageList
          service={service}
          controller={screenshotsController}
          value={screenshotValues}
          appResourceId={appResourceId ?? undefined}
          maxFiles={MAX_PLUGIN_SCREENSHOTS}
          itemSizePx={72}
          disabled={slotsDisabled}
          copy={uploadCopy}
          description={imagesCopy.screenshotsHint(MAX_PLUGIN_SCREENSHOTS)}
        />
      </div>
    </div>
  );
}
