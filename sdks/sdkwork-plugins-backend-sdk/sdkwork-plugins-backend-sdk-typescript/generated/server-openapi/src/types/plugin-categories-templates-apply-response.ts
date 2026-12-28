import type { CategoryTemplateApplyResult } from './category-template-apply-result';

export interface PluginCategoriesTemplatesApplyResponse {
  code: 0;
  data: unknown & { item: CategoryTemplateApplyResult; };
  /** Server-owned request correlation id. */
  traceId: string;
}
