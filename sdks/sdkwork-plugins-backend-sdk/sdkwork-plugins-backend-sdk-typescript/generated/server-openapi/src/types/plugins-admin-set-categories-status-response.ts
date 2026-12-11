import type { PluginBulkSetStatusResult } from './plugin-bulk-set-status-result';

export interface PluginsAdminSetCategoriesStatusResponse {
  code: 0;
  data: unknown & PluginBulkSetStatusResult;
  /** Server-owned request correlation id. */
  traceId: string;
}
