export interface FeaturedShelfItemRecord {
  /** The owning surface's key for the record, such as a plugin key. */
  itemKey: string;
  sortOrder: number;
  /** Whether a one-click collection install includes this member. */
  installWithCollection: boolean;
  displayName?: string | null;
  displayDescription?: string | null;
}
