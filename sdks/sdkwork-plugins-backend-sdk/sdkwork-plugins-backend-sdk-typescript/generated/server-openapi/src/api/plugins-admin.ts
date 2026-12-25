import { backendApiPath } from './paths';
import type { ApiRequestOptions, HttpClient } from '../http/client';

import type { ApplyCategoryTemplateCommand, ApplyDataTemplateCommand, CategoryTemplateApplyResult, CategoryTemplateCatalog, CreatePluginCategoryCommand, CreatePluginCommand, DataTemplateApplyResult, DataTemplateCatalog, FeaturedShelfRecord, MovePluginCategoryCommand, PageInfo, PluginBulkSetStatusResult, PluginCategoryRecord, PluginRecord, PluginSummary, PublicMarketPublicationRecord, SdkWorkCommandData, SetPluginCategoriesStatusCommand, SetPluginsStatusCommand, UpdatePluginCategoryCommand, UpdatePluginCommand, UpdateVisibilityPolicyCommand, UploadedPluginArchive, UploadPluginArchiveCommand, UpsertFeaturedShelfCommand, VisibilityPolicyRecord } from '../types';


export class PluginsAdminDataTemplatesApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** Plugins pluginsAdmin.dataTemplates.retrieve */
  async retrieve(requestOptions?: ApiRequestOptions): Promise<DataTemplateCatalog> {
    return this.client.request<DataTemplateCatalog>(backendApiPath(`/plugin_templates`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** Plugins pluginsAdmin.dataTemplates.apply */
  async apply(templateCode: string, body: ApplyDataTemplateCommand, requestOptions?: ApiRequestOptions): Promise<DataTemplateApplyResult> {
    return this.client.request<DataTemplateApplyResult>(backendApiPath(`/plugin_templates/${serializePathParameter(templateCode, { name: 'templateCode', style: 'simple', explode: false })}/apply`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export class PluginsAdminCategoryTemplatesApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** Plugins pluginsAdmin.categoryTemplates.retrieve */
  async retrieve(requestOptions?: ApiRequestOptions): Promise<CategoryTemplateCatalog> {
    return this.client.request<CategoryTemplateCatalog>(backendApiPath(`/plugin_categories/templates`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** Plugins pluginsAdmin.categoryTemplates.apply */
  async apply(templateCode: string, body: ApplyCategoryTemplateCommand, requestOptions?: ApiRequestOptions): Promise<CategoryTemplateApplyResult> {
    return this.client.request<CategoryTemplateApplyResult>(backendApiPath(`/plugin_categories/templates/${serializePathParameter(templateCode, { name: 'templateCode', style: 'simple', explode: false })}/apply`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export interface PluginsAdminFeaturedShelvesListParams {
  scope?: string;
}

export interface PluginsAdminFeaturedShelvesListPublicParams {
  scope?: string;
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
}

export class PluginsAdminFeaturedShelvesApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** Plugins pluginsAdmin.featuredShelves.upsert */
  async upsert(scope: 'plugin' | 'skill' | 'mcp' | 'expert', shelfCode: string, body: UpsertFeaturedShelfCommand, requestOptions?: ApiRequestOptions): Promise<{ item?: FeaturedShelfRecord; }> {
    return this.client.request<{ item?: FeaturedShelfRecord; }>(backendApiPath(`/plugins/featured_shelves/${serializePathParameter(scope, { name: 'scope', style: 'simple', explode: false })}/${serializePathParameter(shelfCode, { name: 'shelfCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PUT' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'data' });
  }

/** Plugins pluginsAdmin.featuredShelves.delete */
  async delete(scope: 'plugin' | 'skill' | 'mcp' | 'expert', shelfCode: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/plugins/featured_shelves/${serializePathParameter(scope, { name: 'scope', style: 'simple', explode: false })}/${serializePathParameter(shelfCode, { name: 'shelfCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }

/** Plugins pluginsAdmin.featuredShelves.list */
  async list(params?: PluginsAdminFeaturedShelvesListParams, requestOptions?: ApiRequestOptions): Promise<{ items: FeaturedShelfRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'scope', value: params?.scope, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: FeaturedShelfRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/plugins/featured_shelves`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** Plugins pluginsAdmin.featuredShelves.listPublic */
  async listPublic(params?: PluginsAdminFeaturedShelvesListPublicParams, requestOptions?: ApiRequestOptions): Promise<{ items: FeaturedShelfRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'scope', value: params?.scope, style: 'form', explode: true, allowReserved: false },
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: FeaturedShelfRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/plugins/featured_shelves/public`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** Plugins pluginsAdmin.featuredShelves.importPublic */
  async importPublic(shelfCode: string, requestOptions?: ApiRequestOptions): Promise<{ item?: FeaturedShelfRecord; }> {
    return this.client.request<{ item?: FeaturedShelfRecord; }>(backendApiPath(`/plugins/featured_shelves/public/${serializePathParameter(shelfCode, { name: 'shelfCode', style: 'simple', explode: false })}/import`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'data' });
  }
}

export interface PluginsAdminListCategoriesParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export interface PluginsAdminListPluginsParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  categoryCode?: string;
  roleCodes?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export interface PluginsAdminSummarizePluginsParams {
  q?: string;
  categoryCode?: string;
  roleCodes?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export interface PluginsAdminListPublicPluginsParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  categoryCode?: string;
  roleCodes?: string;
}

export interface PluginsAdminListPublicCategoriesParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export class PluginsAdminApi {
  private client: HttpClient;
  public readonly featuredShelves: PluginsAdminFeaturedShelvesApi;
  public readonly categoryTemplates: PluginsAdminCategoryTemplatesApi;
  public readonly dataTemplates: PluginsAdminDataTemplatesApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.featuredShelves = new PluginsAdminFeaturedShelvesApi(client);
    this.categoryTemplates = new PluginsAdminCategoryTemplatesApi(client);
    this.dataTemplates = new PluginsAdminDataTemplatesApi(client);
  }


/** Plugins pluginsAdmin.listCategories */
  async listCategories(params?: PluginsAdminListCategoriesParams, requestOptions?: ApiRequestOptions): Promise<{ items: PluginCategoryRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'lifecycle_status', value: params?.lifecycleStatus, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: PluginCategoryRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/plugin_categories`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** Plugins pluginsAdmin.createCategory */
  async createCategory(body: CreatePluginCategoryCommand, requestOptions?: ApiRequestOptions): Promise<PluginCategoryRecord> {
    return this.client.request<PluginCategoryRecord>(backendApiPath(`/plugin_categories`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** Plugins pluginsAdmin.updateCategory */
  async updateCategory(categoryCode: string, body: UpdatePluginCategoryCommand, requestOptions?: ApiRequestOptions): Promise<PluginCategoryRecord> {
    return this.client.request<PluginCategoryRecord>(backendApiPath(`/plugin_categories/${serializePathParameter(categoryCode, { name: 'categoryCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PATCH' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** Plugins pluginsAdmin.deleteCategory */
  async deleteCategory(categoryCode: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/plugin_categories/${serializePathParameter(categoryCode, { name: 'categoryCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }

/** Plugins pluginsAdmin.moveCategory */
  async moveCategory(categoryCode: string, body: MovePluginCategoryCommand, requestOptions?: ApiRequestOptions): Promise<SdkWorkCommandData> {
    return this.client.request<SdkWorkCommandData>(backendApiPath(`/plugin_categories/${serializePathParameter(categoryCode, { name: 'categoryCode', style: 'simple', explode: false })}/move_category`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'command' });
  }

/** Plugins pluginsAdmin.listPlugins */
  async listPlugins(params?: PluginsAdminListPluginsParams, requestOptions?: ApiRequestOptions): Promise<{ items: PluginRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'category_code', value: params?.categoryCode, style: 'form', explode: true, allowReserved: false },
      { name: 'role_codes', value: params?.roleCodes, style: 'form', explode: true, allowReserved: false },
      { name: 'lifecycle_status', value: params?.lifecycleStatus, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: PluginRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/plugins`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** Plugins pluginsAdmin.createPlugin */
  async createPlugin(body: CreatePluginCommand, requestOptions?: ApiRequestOptions): Promise<PluginRecord> {
    return this.client.request<PluginRecord>(backendApiPath(`/plugins`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** Plugins pluginsAdmin.summarizePlugins */
  async summarizePlugins(params?: PluginsAdminSummarizePluginsParams, requestOptions?: ApiRequestOptions): Promise<PluginSummary> {
    const query = buildQueryString([
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'category_code', value: params?.categoryCode, style: 'form', explode: true, allowReserved: false },
      { name: 'role_codes', value: params?.roleCodes, style: 'form', explode: true, allowReserved: false },
      { name: 'lifecycle_status', value: params?.lifecycleStatus, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<PluginSummary>(appendQueryString(backendApiPath(`/plugins/summary`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'data' });
  }

/** Plugins pluginsAdmin.updatePlugin */
  async updatePlugin(pluginKey: string, body: UpdatePluginCommand, requestOptions?: ApiRequestOptions): Promise<PluginRecord> {
    return this.client.request<PluginRecord>(backendApiPath(`/plugins/${serializePathParameter(pluginKey, { name: 'pluginKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PUT' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** Plugins pluginsAdmin.deletePlugin */
  async deletePlugin(pluginKey: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/plugins/${serializePathParameter(pluginKey, { name: 'pluginKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }

/** Plugins pluginsAdmin.getVisibilityPolicy */
  async getVisibilityPolicy(requestOptions?: ApiRequestOptions): Promise<VisibilityPolicyRecord> {
    return this.client.request<VisibilityPolicyRecord>(backendApiPath(`/plugins/visibility_policy`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** Plugins pluginsAdmin.updateVisibilityPolicy */
  async updateVisibilityPolicy(body: UpdateVisibilityPolicyCommand, requestOptions?: ApiRequestOptions): Promise<VisibilityPolicyRecord> {
    return this.client.request<VisibilityPolicyRecord>(backendApiPath(`/plugins/visibility_policy`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PUT' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** Plugins pluginsAdmin.setPluginsStatus */
  async setPluginsStatus(body: SetPluginsStatusCommand, requestOptions?: ApiRequestOptions): Promise<PluginBulkSetStatusResult> {
    return this.client.request<PluginBulkSetStatusResult>(backendApiPath(`/plugins/bulk_status`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'data' });
  }

/** Plugins pluginsAdmin.uploadArchive */
  async uploadArchive(body: UploadPluginArchiveCommand, requestOptions?: ApiRequestOptions): Promise<UploadedPluginArchive> {
    return this.client.request<UploadedPluginArchive>(backendApiPath(`/plugins/upload_archive`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'data' });
  }

/** Plugins pluginsAdmin.setCategoriesStatus */
  async setCategoriesStatus(body: SetPluginCategoriesStatusCommand, requestOptions?: ApiRequestOptions): Promise<PluginBulkSetStatusResult> {
    return this.client.request<PluginBulkSetStatusResult>(backendApiPath(`/plugin_categories/bulk_status`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'data' });
  }

/** Plugins pluginsAdmin.listPublicPlugins */
  async listPublicPlugins(params?: PluginsAdminListPublicPluginsParams, requestOptions?: ApiRequestOptions): Promise<{ items: PluginRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'category_code', value: params?.categoryCode, style: 'form', explode: true, allowReserved: false },
      { name: 'role_codes', value: params?.roleCodes, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: PluginRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/plugins/public`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** Plugins pluginsAdmin.importPublicPlugin */
  async importPublicPlugin(pluginKey: string, requestOptions?: ApiRequestOptions): Promise<PluginRecord> {
    return this.client.request<PluginRecord>(backendApiPath(`/plugins/public/${serializePathParameter(pluginKey, { name: 'pluginKey', style: 'simple', explode: false })}/import`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }

/** Plugins pluginsAdmin.listPublicCategories */
  async listPublicCategories(params?: PluginsAdminListPublicCategoriesParams, requestOptions?: ApiRequestOptions): Promise<{ items: PluginCategoryRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'lifecycle_status', value: params?.lifecycleStatus, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: PluginCategoryRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/plugin_categories/public`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** Plugins pluginsAdmin.importPublicCategory */
  async importPublicCategory(categoryCode: string, requestOptions?: ApiRequestOptions): Promise<PluginCategoryRecord> {
    return this.client.request<PluginCategoryRecord>(backendApiPath(`/plugin_categories/public/${serializePathParameter(categoryCode, { name: 'categoryCode', style: 'simple', explode: false })}/import`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }

/** Plugins pluginsAdmin.publishPublicPlugin */
  async publishPublicPlugin(pluginKey: string, requestOptions?: ApiRequestOptions): Promise<PublicMarketPublicationRecord> {
    return this.client.request<PublicMarketPublicationRecord>(backendApiPath(`/plugins/public/${serializePathParameter(pluginKey, { name: 'pluginKey', style: 'simple', explode: false })}/publish`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }

/** Plugins pluginsAdmin.unpublishPublicPlugin */
  async unpublishPublicPlugin(pluginKey: string, requestOptions?: ApiRequestOptions): Promise<SdkWorkCommandData> {
    return this.client.request<SdkWorkCommandData>(backendApiPath(`/plugins/public/${serializePathParameter(pluginKey, { name: 'pluginKey', style: 'simple', explode: false })}/unpublish`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'command' });
  }

/** Plugins pluginsAdmin.listPublicPluginPublications */
  async listPublicPluginPublications(requestOptions?: ApiRequestOptions): Promise<{ items: PublicMarketPublicationRecord[]; pageInfo: PageInfo; }> {
    return this.client.request<{ items: PublicMarketPublicationRecord[]; pageInfo: PageInfo; }>(backendApiPath(`/plugins/public/publications`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }
}

export function createPluginsAdminApi(client: HttpClient): PluginsAdminApi {
  return new PluginsAdminApi(client);
}

function appendQueryString(path: string, rawQueryString: string): string {
  const query = rawQueryString.replace(/^\?+/, '');
  if (!query) {
    return path;
  }
  return path.includes('?') ? `${path}&${query}` : `${path}?${query}`;
}

interface PathParameterSpec {
  name: string;
  style: string;
  explode: boolean;
}

function serializePathParameter(value: unknown, spec: PathParameterSpec): string {
  if (value === undefined || value === null) {
    return '';
  }

  const style = spec.style || 'simple';
  if (Array.isArray(value)) {
    return serializePathArray(spec.name, value, style, spec.explode);
  }
  if (typeof value === 'object') {
    return serializePathObject(spec.name, value as Record<string, unknown>, style, spec.explode);
  }
  return pathPrefix(spec.name, style, false) + encodePathValue(serializePathPrimitive(value));
}

function serializePathArray(name: string, values: unknown[], style: string, explode: boolean): string {
  const serialized = values
    .filter((item) => item !== undefined && item !== null)
    .map((item) => encodePathValue(serializePathPrimitive(item)));
  if (serialized.length === 0) {
    return pathPrefix(name, style, false);
  }
  if (style === 'matrix') {
    return explode
      ? serialized.map((item) => `;${name}=${item}`).join('')
      : `;${name}=${serialized.join(',')}`;
  }
  return pathPrefix(name, style, false) + serialized.join(explode ? '.' : ',');
}

function serializePathObject(name: string, value: Record<string, unknown>, style: string, explode: boolean): string {
  const entries = Object.entries(value).filter(([, entryValue]) => entryValue !== undefined && entryValue !== null);
  if (entries.length === 0) {
    return pathPrefix(name, style, true);
  }
  if (style === 'matrix') {
    return explode
      ? entries.map(([key, entryValue]) => `;${encodePathValue(key)}=${encodePathValue(serializePathPrimitive(entryValue))}`).join('')
      : `;${name}=${entries.flatMap(([key, entryValue]) => [encodePathValue(key), encodePathValue(serializePathPrimitive(entryValue))]).join(',')}`;
  }
  const serialized = explode
    ? entries.map(([key, entryValue]) => `${encodePathValue(key)}=${encodePathValue(serializePathPrimitive(entryValue))}`).join(style === 'label' ? '.' : ',')
    : entries.flatMap(([key, entryValue]) => [encodePathValue(key), encodePathValue(serializePathPrimitive(entryValue))]).join(',');
  return pathPrefix(name, style, true) + serialized;
}

function pathPrefix(name: string, style: string, _objectValue: boolean): string {
  if (style === 'label') return '.';
  if (style === 'matrix') return `;${name}`;
  return '';
}

function encodePathValue(value: string): string {
  return encodeURIComponent(value);
}

function serializePathPrimitive(value: unknown): string {
  if (value instanceof Date) {
    return value.toISOString();
  }
  if (typeof value === 'object') {
    return JSON.stringify(value);
  }
  return String(value);
}
interface QueryParameterSpec {
  name: string;
  value: unknown;
  style: string;
  explode: boolean;
  allowReserved: boolean;
  contentType?: string;
}

function buildQueryString(parameters: QueryParameterSpec[]): string {
  const pairs: string[] = [];
  for (const parameter of parameters) {
    appendSerializedParameter(pairs, parameter);
  }
  return pairs.join('&');
}

function appendSerializedParameter(pairs: string[], parameter: QueryParameterSpec): void {
  if (parameter.value === undefined || parameter.value === null) {
    return;
  }

  if (parameter.contentType) {
    pairs.push(`${encodeQueryComponent(parameter.name)}=${encodeQueryValue(JSON.stringify(parameter.value), parameter.allowReserved)}`);
    return;
  }

  const style = parameter.style || 'form';
  if (style === 'deepObject') {
    appendDeepObjectParameter(pairs, parameter.name, parameter.value, parameter.allowReserved);
    return;
  }

  if (Array.isArray(parameter.value)) {
    appendArrayParameter(pairs, parameter.name, parameter.value, style, parameter.explode, parameter.allowReserved);
    return;
  }

  if (typeof parameter.value === 'object') {
    appendObjectParameter(pairs, parameter.name, parameter.value as Record<string, unknown>, style, parameter.explode, parameter.allowReserved);
    return;
  }

  pairs.push(`${encodeQueryComponent(parameter.name)}=${encodeQueryValue(serializePrimitive(parameter.value), parameter.allowReserved)}`);
}

function appendArrayParameter(
  pairs: string[],
  name: string,
  value: unknown[],
  style: string,
  explode: boolean,
  allowReserved: boolean,
): void {
  const values = value
    .filter((item) => item !== undefined && item !== null)
    .map((item) => serializePrimitive(item));
  if (values.length === 0) {
    return;
  }

  if (style === 'form' && explode) {
    for (const item of values) {
      pairs.push(`${encodeQueryComponent(name)}=${encodeQueryValue(item, allowReserved)}`);
    }
    return;
  }

  pairs.push(`${encodeQueryComponent(name)}=${encodeQueryValue(values.join(','), allowReserved)}`);
}

function appendObjectParameter(
  pairs: string[],
  name: string,
  value: Record<string, unknown>,
  style: string,
  explode: boolean,
  allowReserved: boolean,
): void {
  const entries = Object.entries(value).filter(([, entryValue]) => entryValue !== undefined && entryValue !== null);
  if (entries.length === 0) {
    return;
  }

  if (style === 'form' && explode) {
    for (const [key, entryValue] of entries) {
      pairs.push(`${encodeQueryComponent(key)}=${encodeQueryValue(serializePrimitive(entryValue), allowReserved)}`);
    }
    return;
  }

  const serialized = entries.flatMap(([key, entryValue]) => [key, serializePrimitive(entryValue)]).join(',');
  pairs.push(`${encodeQueryComponent(name)}=${encodeQueryValue(serialized, allowReserved)}`);
}

function appendDeepObjectParameter(
  pairs: string[],
  name: string,
  value: unknown,
  allowReserved: boolean,
): void {
  if (!value || typeof value !== 'object' || Array.isArray(value)) {
    pairs.push(`${encodeQueryComponent(name)}=${encodeQueryValue(serializePrimitive(value), allowReserved)}`);
    return;
  }

  for (const [key, entryValue] of Object.entries(value as Record<string, unknown>)) {
    if (entryValue === undefined || entryValue === null) {
      continue;
    }
    pairs.push(`${encodeQueryComponent(`${name}[${key}]`)}=${encodeQueryValue(serializePrimitive(entryValue), allowReserved)}`);
  }
}

function serializePrimitive(value: unknown): string {
  if (value instanceof Date) {
    return value.toISOString();
  }
  if (typeof value === 'object') {
    return JSON.stringify(value);
  }
  return String(value);
}

function encodeQueryComponent(value: string): string {
  return encodeURIComponent(value);
}

function encodeQueryValue(value: string, allowReserved: boolean): string {
  const encoded = encodeURIComponent(value);
  if (!allowReserved) {
    return encoded;
  }
  return encoded.replace(/%3A/gi, ':')
    .replace(/%2F/gi, '/')
    .replace(/%3F/gi, '?')
    .replace(/%23/gi, '#')
    .replace(/%5B/gi, '[')
    .replace(/%5D/gi, ']')
    .replace(/%40/gi, '@')
    .replace(/%21/gi, '!')
    .replace(/%24/gi, '$')
    .replace(/%26/gi, '&')
    .replace(/%27/gi, "'")
    .replace(/%28/gi, '(')
    .replace(/%29/gi, ')')
    .replace(/%2A/gi, '*')
    .replace(/%2B/gi, '+')
    .replace(/%2C/gi, ',')
    .replace(/%3B/gi, ';')
    .replace(/%3D/gi, '=');
}
