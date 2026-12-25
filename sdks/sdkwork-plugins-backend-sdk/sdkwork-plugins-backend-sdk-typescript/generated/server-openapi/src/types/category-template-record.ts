import type { CategoryTemplateNodeRecord } from './category-template-node-record';

export interface CategoryTemplateRecord {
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
  nodeCount: number;
  maxDepth: number;
  nodes: CategoryTemplateNodeRecord[];
}
