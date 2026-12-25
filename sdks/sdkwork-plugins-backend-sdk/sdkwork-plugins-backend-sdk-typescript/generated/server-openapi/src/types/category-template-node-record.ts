export interface CategoryTemplateNodeRecord {
  code: string;
  parentCode: string | null;
  name: string;
  nameEn: string;
  description: string | null;
  descriptionEn: string | null;
  sortOrder: number;
  iconRef: string | null;
  tags: string[];
}
