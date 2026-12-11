export interface PluginBulkSetStatusResult {
  /** Rows moved by the flip; `0` when nothing sat at the source status (the command is idempotent). */
  updated_count: number;
  source_status: 'draft' | 'active' | 'disabled' | 'archived' | 'deleted';
  target_status: 'draft' | 'active' | 'disabled' | 'archived' | 'deleted';
}
