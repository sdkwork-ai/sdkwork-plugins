import type { FeaturedShelfMemberCommand } from './featured-shelf-member-command';

export interface UpsertFeaturedShelfCommand {
  scope: 'plugin' | 'skill' | 'mcp' | 'expert';
  shelfCode: string;
  kind: 'item' | 'collection';
  title: string;
  description?: string | null;
  titleLocales?: Record<string, string>;
  descriptionLocales?: Record<string, string>;
  artworkUrl?: string | null;
  sortOrder?: number;
  visibility?: 'private' | 'organization' | 'tenant' | 'public';
  allowedRoleCodes?: string[];
  members: FeaturedShelfMemberCommand[];
}
