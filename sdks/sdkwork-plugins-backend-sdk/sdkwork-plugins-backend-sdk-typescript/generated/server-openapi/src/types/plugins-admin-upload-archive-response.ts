import type { UploadedPluginArchive } from './uploaded-plugin-archive';

export interface PluginsAdminUploadArchiveResponse {
  code: 0;
  data: unknown & UploadedPluginArchive;
  /** Server-owned request correlation id. */
  traceId: string;
}
