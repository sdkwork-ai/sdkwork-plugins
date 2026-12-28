import {
  SdkworkBackendClient,
  type CreatePluginCategoryCommand,
  type CreatePluginCommand,
  type FeaturedShelfRecord,
  type MovePluginCategoryCommand,
  type PluginBulkSetStatusResult,
  type PluginCategoryRecord,
  type PluginRecord,
  type SetPluginCategoriesStatusCommand,
  type SetPluginsStatusCommand,
  type UpdatePluginCategoryCommand,
  type UpdatePluginCommand,
  type UpdateVisibilityPolicyCommand,
  type UpsertFeaturedShelfCommand,
  type VisibilityPolicyRecord,
} from '@sdkwork/plugins-backend-sdk';
import type { SdkworkDriveAppClient } from '@sdkwork/drive-app-sdk';
import type { SdkworkPluginsAppClient as SdkworkCatalogSdkClient } from '@sdkwork/plugins-app-sdk';

import { resolvePluginsAdminCopy } from './copy/pluginsAdminCopy.ts';

/**
 * List query parameters of the generated backend client. The generated API
 * barrel does not re-export the `*ListParams` interfaces, so the type is
 * derived from the client method signature it parameterizes.
 */
export type PluginsAdminListParams = Parameters<
  SdkworkBackendClient['pluginsAdmin']['plugins']['list']
>[0];

/** Generated list envelope: `{ items, pageInfo }` per operation. */
export type PluginsAdminPluginPage = Awaited<
  ReturnType<SdkworkBackendClient['pluginsAdmin']['plugins']['list']>
>;

export type PluginsAdminCategoryPage = Awaited<
  ReturnType<SdkworkBackendClient['pluginsAdmin']['pluginCategories']['list']>
>;

export type {
  CreatePluginCategoryCommand,
  CreatePluginCommand,
  FeaturedShelfRecord,
  MovePluginCategoryCommand,
  PluginBulkSetStatusResult,
  PluginCategoryRecord,
  PluginRecord,
  SetPluginCategoriesStatusCommand,
  SetPluginsStatusCommand,
  UpdatePluginCategoryCommand,
  UpdatePluginCommand,
  UpsertFeaturedShelfCommand,
};

/**
 * Runtime ports the Plugins admin block needs from its composing host.
 *
 * The admin block never constructs transport itself: the host binds a backend
 * client factory (same-origin base URL, host session token manager) through
 * {@link configurePluginsAdminRuntime} before the first render.
 */
export interface PluginsAdminRuntime {
  getBackendSdkClient: () => SdkworkBackendClient;
  /** Drive client used by the three-mode artifact source editor. */
  getDriveSdkClient: () => SdkworkDriveAppClient;
  /**
   * Catalog client, used to resolve marketplace records (shelf member
   * candidates). Shelf listing itself reads through the backend client so
   * the editor keeps placements whose plugin is currently disabled.
   */
  getCatalogSdkClient?: () => SdkworkCatalogSdkClient;
  /**
   * Optional target space for uploaded plugin archives. When omitted, the
   * upload service uses the first active space visible to the operator.
   */
  getDriveSpaceId?: () => string | undefined;
}

let runtime: PluginsAdminRuntime | null = null;

export function configurePluginsAdminRuntime(next: PluginsAdminRuntime): void {
  runtime = next;
}

export function getPluginsAdminBackendSdkClient(): SdkworkBackendClient {
  if (!runtime) {
    throw new Error(resolvePluginsAdminCopy().errors.runtimeNotConfigured);
  }
  return runtime.getBackendSdkClient();
}

export function getPluginsAdminDriveSdkClient(): SdkworkDriveAppClient {
  if (!runtime) {
    throw new Error(resolvePluginsAdminCopy().errors.runtimeNotConfigured);
  }
  return runtime.getDriveSdkClient();
}

export function getPluginsAdminDriveSpaceId(): string | undefined {
  const value = runtime?.getDriveSpaceId?.();
  return value?.trim() ? value.trim() : undefined;
}

export async function listPluginCategories(
  params?: PluginsAdminListParams,
): Promise<PluginsAdminCategoryPage> {
  return getPluginsAdminBackendSdkClient().pluginsAdmin.pluginCategories.list(params);
}

/** Reads the tenant's role-restriction switch for the plugin catalog. */
export async function getVisibilityPolicy(): Promise<VisibilityPolicyRecord> {
  return getPluginsAdminBackendSdkClient().pluginsAdmin.visibilityPolicy.retrieve();
}

/** Flips the tenant's role-restriction switch with optimistic concurrency. */
export async function updateVisibilityPolicy(
  body: UpdateVisibilityPolicyCommand,
): Promise<VisibilityPolicyRecord> {
  return getPluginsAdminBackendSdkClient().pluginsAdmin.visibilityPolicy.update(body);
}

export async function createPluginCategory(
  body: CreatePluginCategoryCommand,
): Promise<PluginCategoryRecord> {
  return getPluginsAdminBackendSdkClient().pluginsAdmin.pluginCategories.create(body);
}

export async function updatePluginCategory(
  categoryCode: string,
  body: UpdatePluginCategoryCommand,
): Promise<PluginCategoryRecord> {
  return getPluginsAdminBackendSdkClient().pluginsAdmin.pluginCategories.update(categoryCode, body);
}

export async function deletePluginCategory(categoryCode: string): Promise<void> {
  await getPluginsAdminBackendSdkClient().pluginsAdmin.pluginCategories.delete(categoryCode);
}

/** One curated shelf as the catalog serves it. */
export interface PluginsAdminFeaturedShelf {
  shelfCode: string;
  scope: 'plugin' | 'skill' | 'mcp' | 'expert';
  kind: 'item' | 'collection';
  title: string;
  description?: string;
  artworkUrl?: string;
  sortOrder: number;
  /**
   * Visibility the shelf is stored with.
   *
   * The shared shelf record has no visibility field yet, so a catalog read
   * cannot report it and this is the platform default (`public`). A host that
   * starts serving the field gets the stored value without a page change.
   */
  visibility: 'private' | 'organization' | 'tenant' | 'public';
  /** Allowed role codes; an empty list means every role. */
  allowedRoleCodes: string[];
  /**
   * Whether the catalog read carried the shelf's visibility and role grants.
   *
   * When false, `visibility` and `allowedRoleCodes` are defaults: the admin page
   * says so instead of presenting them as stored curation.
   */
  accessReported: boolean;
  items: {
    itemKey: string;
    sortOrder: number;
    installWithCollection: boolean;
    displayName?: string;
    displayDescription?: string;
  }[];
}

/**
 * The curated shelves of one scope, for curation editing.
 *
 * The editor reads through the backend listing, which keeps every member —
 * including placements whose plugin is currently disabled — so saving a shelf
 * never silently drops a placement the market merely hides today. The
 * marketplace keeps its own visibility-gated read on the app surface.
 */
export async function listFeaturedShelves(
  scope: 'plugin' | 'skill' | 'mcp' | 'expert' = 'plugin',
): Promise<PluginsAdminFeaturedShelf[]> {
  const page = await getPluginsAdminBackendSdkClient().pluginsAdmin.featuredShelves.list({
    scope,
  });
  return (page.items ?? []).map(shelf => {
    // The generated catalog record does not type the two access fields, but a
    // backend may already send them. Read them through a guarded widening so
    // the page shows stored curation the moment the record publishes it.
    const stored = shelf as typeof shelf & {
      visibility?: unknown;
      allowedRoleCodes?: unknown;
    };
    const visibility = isFeaturedVisibility(stored.visibility) ? stored.visibility : 'public';
    const allowedRoleCodes = isStringArray(stored.allowedRoleCodes)
      ? [...stored.allowedRoleCodes]
      : [];
    return {
      shelfCode: shelf.shelfCode,
      scope: shelf.scope,
      kind: shelf.kind === 'collection' ? 'collection' : 'item',
      title: shelf.title,
      ...(shelf.description == null ? {} : { description: shelf.description }),
      ...(shelf.artworkUrl == null ? {} : { artworkUrl: shelf.artworkUrl }),
      sortOrder: shelf.sortOrder,
      visibility,
      allowedRoleCodes,
      accessReported:
        isFeaturedVisibility(stored.visibility) && isStringArray(stored.allowedRoleCodes),
      items: shelf.items.map(item => ({
        itemKey: item.itemKey,
        sortOrder: item.sortOrder,
        installWithCollection: item.installWithCollection,
        ...(item.displayName == null ? {} : { displayName: item.displayName }),
        ...(item.displayDescription == null ? {} : { displayDescription: item.displayDescription }),
      })),
    };
  });
}

/**
 * Place or replace one curated shelf.
 *
 * The request carries the shelf's whole member set, so the call is idempotent:
 * a member no longer listed is removed by the same request that edits the rest.
 */
export async function upsertFeaturedShelf(
  scope: 'plugin' | 'skill' | 'mcp' | 'expert',
  shelfCode: string,
  body: UpsertFeaturedShelfCommand,
): Promise<FeaturedShelfRecord> {
  const stored = await getPluginsAdminBackendSdkClient()
    .pluginsAdmin.featuredShelves.update(scope, shelfCode, body);
  if (stored?.item === undefined) {
    throw new Error(`featured shelf ${scope}/${shelfCode} came back empty`);
  }
  return stored.item;
}

/** Remove one curated shelf and its members. */
export async function deleteFeaturedShelf(
  scope: 'plugin' | 'skill' | 'mcp' | 'expert',
  shelfCode: string,
): Promise<void> {
  await getPluginsAdminBackendSdkClient()
    .pluginsAdmin.featuredShelves.delete(scope, shelfCode);
}

/**
 * Moves one category one position up or down in the registry order.
 *
 * The move is a server-side command: the page only knows its own window, so
 * the backend owns the neighbour lookup and the registry renumbering.
 */
export async function movePluginCategory(
  categoryCode: string,
  direction: 'up' | 'down',
): Promise<void> {
  const body: MovePluginCategoryCommand = { direction };
  await getPluginsAdminBackendSdkClient().pluginsAdmin.pluginCategories.moveCategory(categoryCode, body);
}

export async function listPlugins(
  params?: PluginsAdminListParams,
): Promise<PluginsAdminPluginPage> {
  return getPluginsAdminBackendSdkClient().pluginsAdmin.plugins.list(params);
}

export async function createPlugin(body: CreatePluginCommand): Promise<PluginRecord> {
  return getPluginsAdminBackendSdkClient().pluginsAdmin.plugins.create(body);
}

export async function updatePlugin(
  pluginKey: string,
  body: UpdatePluginCommand,
): Promise<PluginRecord> {
  return getPluginsAdminBackendSdkClient().pluginsAdmin.plugins.update(pluginKey, body);
}

export async function deletePlugin(pluginKey: string): Promise<void> {
  return getPluginsAdminBackendSdkClient().pluginsAdmin.plugins.delete(pluginKey);
}

/**
 * Tenant-wide bulk plugin enable/disable in one backend statement: `active`
 * enables every disabled plugin, `disabled` disables every active one,
 * optionally narrowed to one category. Drafts and archived plugins never
 * move.
 */
export async function setPluginsStatus(
  body: SetPluginsStatusCommand,
): Promise<PluginBulkSetStatusResult> {
  return getPluginsAdminBackendSdkClient().pluginsAdmin.plugins.bulkStatus(body);
}

/**
 * Tenant-wide bulk category enable/disable, scoped to the caller's tenant.
 */
export async function setPluginCategoriesStatus(
  body: SetPluginCategoriesStatusCommand,
): Promise<PluginBulkSetStatusResult> {
  return getPluginsAdminBackendSdkClient().pluginsAdmin.pluginCategories.bulkStatus(body);
}

function isFeaturedVisibility(
  value: unknown,
): value is 'private' | 'organization' | 'tenant' | 'public' {
  return (
    value === 'private' ||
    value === 'organization' ||
    value === 'tenant' ||
    value === 'public'
  );
}

function isStringArray(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((item: unknown) => typeof item === 'string');
}
