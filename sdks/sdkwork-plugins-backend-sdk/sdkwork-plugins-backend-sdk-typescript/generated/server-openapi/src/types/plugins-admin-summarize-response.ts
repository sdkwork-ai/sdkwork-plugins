import type { PluginSummary } from './plugin-summary';

export interface PluginsAdminSummarizeResponse {
  code: 0;
  data: unknown & PluginSummary;
  /** Server-owned request correlation id. */
  traceId: string;
}
