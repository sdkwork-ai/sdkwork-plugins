export interface CreatePluginCategoryCommand {
  categoryCode: string;
  name: string;
  description?: string;
  /** Localized display names keyed by BCP-47 locale. */
  nameLocales?: Record<string, string>;
  /** Localized descriptions keyed by BCP-47 locale. */
  descriptionLocales?: Record<string, string>;
  /** Parent category id; omitted or `0` creates a top-level category. */
  parentId?: string;
  /** Registry position; omitted appends the category after the last row. */
  sortOrder?: number;
  /** Drive image reference used as the category logo. */
  iconRef?: string;
  /** Free-form taxonomy tags used for filtering and display. */
  tags?: string[];
  /** Free-form category attributes keyed by operator-defined names. */
  attributes?: Record<string, string>;
  /** Writable lifecycle of the category. `deleted` is reachable only through the delete operation. */
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}
