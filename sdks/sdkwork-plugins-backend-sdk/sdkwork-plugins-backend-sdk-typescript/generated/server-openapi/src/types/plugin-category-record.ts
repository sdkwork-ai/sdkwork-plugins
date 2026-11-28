export interface PluginCategoryRecord {
  /** Snowflake entity id serialized as a decimal string (API_SPEC §13.6). */
  id: string;
  uuid: string;
  categoryCode: string;
  name: string;
  description?: string | null;
  /** Localized display names keyed by BCP-47 locale. */
  nameLocales: Record<string, string>;
  /** Localized descriptions keyed by BCP-47 locale. */
  descriptionLocales: Record<string, string>;
  /** Parent category id; `0` is the top-level sentinel. */
  parentId: string;
  sortOrder: number;
  /** Drive image reference used as the category logo. */
  iconRef: string | null;
  /** Free-form taxonomy tags used for filtering and display. */
  tags: string[];
  /** Free-form category attributes keyed by operator-defined names. */
  attributes: Record<string, string>;
  lifecycleStatus: 'draft' | 'active' | 'disabled' | 'archived' | 'deleted';
  version: string;
  createdAt: string;
  updatedAt: string;
}
