import type { CategoryTemplateIndustryRecord } from './category-template-industry-record';
import type { CategoryTemplateRecord } from './category-template-record';

export interface CategoryTemplateCatalog {
  catalogVersion: string;
  updatedAt: string;
  industries: CategoryTemplateIndustryRecord[];
  templates: CategoryTemplateRecord[];
}
