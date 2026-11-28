import type { FeaturedShelfRecord } from './featured-shelf-record';

export interface PluginsAdminFeaturedShelvesUpsertResponse {
  code: 0;
  data: unknown & { item?: FeaturedShelfRecord; };
  /** Server-owned request correlation id. */
  traceId: string;
}
