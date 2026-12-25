import type { PublicMarketPublicationRecord } from './public-market-publication-record';

export interface PluginsAdminPublishPublicResponse {
  code: 0;
  data: unknown & { item: PublicMarketPublicationRecord; };
  /** Server-owned request correlation id. */
  traceId: string;
}
