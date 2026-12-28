import type { DataTemplateApplyResult } from './data-template-apply-result';

export interface DataTemplatesApplyResponse {
  code: 0;
  data: unknown & { item: DataTemplateApplyResult; };
  /** Server-owned request correlation id. */
  traceId: string;
}
