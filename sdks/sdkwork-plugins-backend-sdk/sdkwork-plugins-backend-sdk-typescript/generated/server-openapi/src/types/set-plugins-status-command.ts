export interface SetPluginsStatusCommand {
  /** Target status: `active` enables every disabled plugin, `disabled` disables every active one. The source status is derived from the target; drafts and archived plugins never move. */
  lifecycleStatus: 'active' | 'disabled';
  /** Optional category narrowing; omitted flips the whole tenant. */
  categoryCode?: string;
}
