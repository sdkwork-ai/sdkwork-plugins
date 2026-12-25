import type { CategoryTemplateCatalog } from './category-template-catalog';

export interface PluginsAdminCategoryTemplatesRetrieveResponse {
  code: 0;
  data: unknown & { item: CategoryTemplateCatalog; };
  /** Server-owned request correlation id. */
  traceId: string;
}
