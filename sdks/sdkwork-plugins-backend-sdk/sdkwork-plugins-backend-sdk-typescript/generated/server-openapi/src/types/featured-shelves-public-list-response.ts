import type { FeaturedShelfRecord } from './featured-shelf-record';
import type { PageInfo } from './page-info';

export interface FeaturedShelvesPublicListResponse {
  code: 0;
  data: unknown & { items: FeaturedShelfRecord[]; pageInfo: PageInfo; };
  /** Server-owned request correlation id. */
  traceId: string;
}
