import type { PageInfo } from './page-info';
import type { PublicMarketPublicationRecord } from './public-market-publication-record';

export interface PluginsAdminListPublicPublicationsResponse {
  code: 0;
  data: unknown & { items: PublicMarketPublicationRecord[]; pageInfo: PageInfo; };
  /** Server-owned request correlation id. */
  traceId: string;
}
