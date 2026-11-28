export interface FeaturedShelfMemberCommand {
  /** The owning catalog's key for the record. */
  itemKey: string;
  sortOrder?: number;
  installWithCollection?: boolean;
  displayName?: string | null;
  displayDescription?: string | null;
}
