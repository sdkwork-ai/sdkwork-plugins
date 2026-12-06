import type { SdkworkDriveAppClient } from '@sdkwork/drive-app-sdk';
import {
  createDriveNodesImagePreviewReader,
  createDriveUploadImageService,
  type DriveUploadImageService,
} from '@sdkwork/drive-upload-image-core';

import { getPluginsAdminDriveSdkClient } from '../pluginsAdminService.ts';
import { PLUGIN_CATALOG_IMAGE_UPLOAD } from '../sdk/uploadDeclaration.ts';

/**
 * Builds the Drive image-upload service injected into the plugin editor's
 * image fields (`DRIVE_SPEC.md` §18.3).
 *
 * Upload intent (`appResourceType`/`scene`/`source`/profile) comes only from
 * the declared `PLUGIN_CATALOG_IMAGE_UPLOAD` slot; the UI component receives
 * the constructed service and never sees the Drive client. Previews are read
 * through the bounded Drive node-content reader, so a stored `drive://`
 * reference is resolved to a transient data URL instead of a presigned link
 * that would expire.
 */
export function createPluginCatalogImageUploadService(
  getClient: () => SdkworkDriveAppClient = getPluginsAdminDriveSdkClient,
): DriveUploadImageService {
  const client = getClient();
  return createDriveUploadImageService({
    uploader: client.uploader,
    declaration: PLUGIN_CATALOG_IMAGE_UPLOAD,
    previewReader: createDriveNodesImagePreviewReader(client.drive.nodes),
  });
}
