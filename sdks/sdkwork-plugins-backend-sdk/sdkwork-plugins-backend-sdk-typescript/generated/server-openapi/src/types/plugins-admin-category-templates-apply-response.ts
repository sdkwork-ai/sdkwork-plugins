import type { CategoryTemplateApplyResult } from './category-template-apply-result';

export interface PluginsAdminCategoryTemplatesApplyResponse {
  code: 0;
  data: unknown & { item: CategoryTemplateApplyResult; };
  /** Server-owned request correlation id. */
  traceId: string;
}
