import type { FeaturedShelfRecord } from './featured-shelf-record';

export interface PluginsAdminFeaturedShelvesImportPublicResponse {
  code: 0;
  data: unknown & { item?: FeaturedShelfRecord; };
  /** Server-owned request correlation id. */
  traceId: string;
}
