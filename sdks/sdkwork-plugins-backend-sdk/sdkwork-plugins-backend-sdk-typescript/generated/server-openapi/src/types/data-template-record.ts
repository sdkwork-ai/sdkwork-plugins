import type { DataTemplateItemRecord } from './data-template-item-record';

export interface DataTemplateRecord {
  templateCode: string;
  industryCode: string;
  industryName: string;
  industryNameEn: string;
  name: string;
  nameEn: string;
  description: string;
  descriptionEn: string;
  version: string;
  sortOrder: number;
  quickStart: boolean;
  requiredCategoryCodes: string[];
  itemCount: number;
  items: DataTemplateItemRecord[];
}
