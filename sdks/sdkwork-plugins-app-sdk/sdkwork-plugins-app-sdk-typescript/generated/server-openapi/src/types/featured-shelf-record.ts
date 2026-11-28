import type { FeaturedShelfItemRecord } from './featured-shelf-item-record';

export interface FeaturedShelfRecord {
  id: string;
  uuid: string;
  /** Stable handle, unique per scope. */
  shelfCode: string;
  scope: 'plugin' | 'skill' | 'mcp' | 'expert';
  kind: 'item' | 'collection';
  title: string;
  description?: string | null;
  titleLocales?: Record<string, string>;
  descriptionLocales?: Record<string, string>;
  artworkUrl?: string | null;
  sortOrder: number;
  items: FeaturedShelfItemRecord[];
}
