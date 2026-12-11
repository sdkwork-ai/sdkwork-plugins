export interface SetPluginCategoriesStatusCommand {
  /** Target status for every category of the caller's tenant. */
  lifecycleStatus: 'active' | 'disabled';
}
