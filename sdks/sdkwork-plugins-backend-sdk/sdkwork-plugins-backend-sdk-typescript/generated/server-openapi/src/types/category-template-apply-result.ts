import type { PluginCategoryRecord } from './plugin-category-record';

export interface CategoryTemplateApplyResult {
  templateCode: string;
  templateVersion: string;
  industryCode: string;
  createdCount: number;
  reusedCount: number;
  totalCount: number;
  items: PluginCategoryRecord[];
}
