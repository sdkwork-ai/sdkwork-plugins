import type { CategoryTemplateIndustryRecord } from './category-template-industry-record';
import type { DataTemplateRecord } from './data-template-record';

export interface DataTemplateCatalog {
  catalogVersion: string;
  updatedAt: string;
  industries: CategoryTemplateIndustryRecord[];
  templates: DataTemplateRecord[];
}
