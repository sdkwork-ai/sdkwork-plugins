export interface PluginSummary {
  /** Every non-deleted plugin matching the filters in the caller's tenant and resolved organization scope. */
  total: string;
  /** Matching plugins in the active lifecycle status. */
  active: string;
  /** Matching plugins in the draft lifecycle status. */
  draft: string;
  /** Matching plugins flagged as featured. */
  featured: string;
}
