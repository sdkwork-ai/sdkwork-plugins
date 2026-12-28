import { backendApiPath } from './paths';
import type { ApiRequestOptions, HttpClient } from '../http/client';

import type { ApplyCategoryTemplateCommand, ApplyDataTemplateCommand, CategoryTemplateApplyResult, CategoryTemplateCatalog, CreatePluginCategoryCommand, CreatePluginCommand, DataTemplateApplyResult, DataTemplateCatalog, FeaturedShelfRecord, MovePluginCategoryCommand, PageInfo, PluginBulkSetStatusResult, PluginCategoryRecord, PluginRecord, PluginSummary, PublicMarketPublicationRecord, SdkWorkCommandData, SetPluginCategoriesStatusCommand, SetPluginsStatusCommand, UpdatePluginCategoryCommand, UpdatePluginCommand, UpdateVisibilityPolicyCommand, UploadedPluginArchive, UploadPluginArchiveCommand, UpsertFeaturedShelfCommand, VisibilityPolicyRecord } from '../types';


export class PluginsAdminDataTemplatesApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** dataTemplates.retrieve */
  async retrieve(requestOptions?: ApiRequestOptions): Promise<DataTemplateCatalog> {
    return this.client.request<DataTemplateCatalog>(backendApiPath(`/plugin_templates`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** dataTemplates.apply */
  async apply(templateCode: string, body: ApplyDataTemplateCommand, requestOptions?: ApiRequestOptions): Promise<DataTemplateApplyResult> {
    return this.client.request<DataTemplateApplyResult>(backendApiPath(`/plugin_templates/${serializePathParameter(templateCode, { name: 'templateCode', style: 'simple', explode: false })}/apply`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export class PluginsAdminMarketplacePublicPublicationsApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** marketplace.public.publications.list */
  async list(requestOptions?: ApiRequestOptions): Promise<{ items: PublicMarketPublicationRecord[]; pageInfo: PageInfo; }> {
    return this.client.request<{ items: PublicMarketPublicationRecord[]; pageInfo: PageInfo; }>(backendApiPath(`/plugins/public/publications`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }
}

export interface PluginsAdminMarketplacePublicListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  categoryCode?: string;
  roleCodes?: string;
}

export class PluginsAdminMarketplacePublicApi {
  private client: HttpClient;
  public readonly publications: PluginsAdminMarketplacePublicPublicationsApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.publications = new PluginsAdminMarketplacePublicPublicationsApi(client);
  }


/** marketplace.public.list */
  async list(params?: PluginsAdminMarketplacePublicListParams, requestOptions?: ApiRequestOptions): Promise<{ items: PluginRecord[]; pageInfo: PageInfo; }> {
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

/** marketplace.public.import */
  async import(pluginKey: string, requestOptions?: ApiRequestOptions): Promise<PluginRecord> {
    return this.client.request<PluginRecord>(backendApiPath(`/plugins/public/${serializePathParameter(pluginKey, { name: 'pluginKey', style: 'simple', explode: false })}/import`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }

/** marketplace.public.publish */
  async publish(pluginKey: string, requestOptions?: ApiRequestOptions): Promise<PublicMarketPublicationRecord> {
    return this.client.request<PublicMarketPublicationRecord>(backendApiPath(`/plugins/public/${serializePathParameter(pluginKey, { name: 'pluginKey', style: 'simple', explode: false })}/publish`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }

/** marketplace.public.unpublish */
  async unpublish(pluginKey: string, requestOptions?: ApiRequestOptions): Promise<SdkWorkCommandData> {
    return this.client.request<SdkWorkCommandData>(backendApiPath(`/plugins/public/${serializePathParameter(pluginKey, { name: 'pluginKey', style: 'simple', explode: false })}/unpublish`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'command' });
  }
}

export class PluginsAdminMarketplaceApi {
  public readonly public: PluginsAdminMarketplacePublicApi;

  constructor(client: HttpClient) {
    this.public = new PluginsAdminMarketplacePublicApi(client);
  }

}

export class PluginsAdminVisibilityPolicyApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** visibilityPolicy.retrieve */
  async retrieve(requestOptions?: ApiRequestOptions): Promise<VisibilityPolicyRecord> {
    return this.client.request<VisibilityPolicyRecord>(backendApiPath(`/plugins/visibility_policy`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** visibilityPolicy.update */
  async update(body: UpdateVisibilityPolicyCommand, requestOptions?: ApiRequestOptions): Promise<VisibilityPolicyRecord> {
    return this.client.request<VisibilityPolicyRecord>(backendApiPath(`/plugins/visibility_policy`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PUT' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export interface PluginsAdminFeaturedShelvesPublicListParams {
  scope?: string;
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
}

export class PluginsAdminFeaturedShelvesPublicApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** featuredShelves.public.list */
  async list(params?: PluginsAdminFeaturedShelvesPublicListParams, requestOptions?: ApiRequestOptions): Promise<{ items: FeaturedShelfRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'scope', value: params?.scope, style: 'form', explode: true, allowReserved: false },
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: FeaturedShelfRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/plugins/featured_shelves/public`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** featuredShelves.public.import */
  async import(shelfCode: string, requestOptions?: ApiRequestOptions): Promise<{ item?: FeaturedShelfRecord; }> {
    return this.client.request<{ item?: FeaturedShelfRecord; }>(backendApiPath(`/plugins/featured_shelves/public/${serializePathParameter(shelfCode, { name: 'shelfCode', style: 'simple', explode: false })}/import`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'data' });
  }
}

export interface PluginsAdminFeaturedShelvesListParams {
  scope?: string;
}

export class PluginsAdminFeaturedShelvesApi {
  private client: HttpClient;
  public readonly public: PluginsAdminFeaturedShelvesPublicApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.public = new PluginsAdminFeaturedShelvesPublicApi(client);
  }


/** featuredShelves.update */
  async update(scope: 'plugin' | 'skill' | 'mcp' | 'expert', shelfCode: string, body: UpsertFeaturedShelfCommand, requestOptions?: ApiRequestOptions): Promise<{ item?: FeaturedShelfRecord; }> {
    return this.client.request<{ item?: FeaturedShelfRecord; }>(backendApiPath(`/plugins/featured_shelves/${serializePathParameter(scope, { name: 'scope', style: 'simple', explode: false })}/${serializePathParameter(shelfCode, { name: 'shelfCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PUT' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'data' });
  }

/** featuredShelves.delete */
  async delete(scope: 'plugin' | 'skill' | 'mcp' | 'expert', shelfCode: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/plugins/featured_shelves/${serializePathParameter(scope, { name: 'scope', style: 'simple', explode: false })}/${serializePathParameter(shelfCode, { name: 'shelfCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }

/** featuredShelves.list */
  async list(params?: PluginsAdminFeaturedShelvesListParams, requestOptions?: ApiRequestOptions): Promise<{ items: FeaturedShelfRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'scope', value: params?.scope, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: FeaturedShelfRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/plugins/featured_shelves`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }
}

export interface PluginsAdminPluginsSummaryRetrieveParams {
  q?: string;
  categoryCode?: string;
  roleCodes?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export class PluginsAdminPluginsSummaryApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** plugins.summary.retrieve */
  async retrieve(params?: PluginsAdminPluginsSummaryRetrieveParams, requestOptions?: ApiRequestOptions): Promise<PluginSummary> {
    const query = buildQueryString([
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'category_code', value: params?.categoryCode, style: 'form', explode: true, allowReserved: false },
      { name: 'role_codes', value: params?.roleCodes, style: 'form', explode: true, allowReserved: false },
      { name: 'lifecycle_status', value: params?.lifecycleStatus, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<PluginSummary>(appendQueryString(backendApiPath(`/plugins/summary`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'data' });
  }
}

export interface PluginsAdminPluginsListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  categoryCode?: string;
  roleCodes?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export class PluginsAdminPluginsApi {
  private client: HttpClient;
  public readonly summary: PluginsAdminPluginsSummaryApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.summary = new PluginsAdminPluginsSummaryApi(client);
  }


/** plugins.list */
  async list(params?: PluginsAdminPluginsListParams, requestOptions?: ApiRequestOptions): Promise<{ items: PluginRecord[]; pageInfo: PageInfo; }> {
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

/** plugins.create */
  async create(body: CreatePluginCommand, requestOptions?: ApiRequestOptions): Promise<PluginRecord> {
    return this.client.request<PluginRecord>(backendApiPath(`/plugins`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** plugins.update */
  async update(pluginKey: string, body: UpdatePluginCommand, requestOptions?: ApiRequestOptions): Promise<PluginRecord> {
    return this.client.request<PluginRecord>(backendApiPath(`/plugins/${serializePathParameter(pluginKey, { name: 'pluginKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PUT' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** plugins.delete */
  async delete(pluginKey: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/plugins/${serializePathParameter(pluginKey, { name: 'pluginKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }

/** plugins.bulkStatus */
  async bulkStatus(body: SetPluginsStatusCommand, requestOptions?: ApiRequestOptions): Promise<PluginBulkSetStatusResult> {
    return this.client.request<PluginBulkSetStatusResult>(backendApiPath(`/plugins/bulk_status`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'data' });
  }

/** plugins.uploadArchive */
  async uploadArchive(body: UploadPluginArchiveCommand, requestOptions?: ApiRequestOptions): Promise<UploadedPluginArchive> {
    return this.client.request<UploadedPluginArchive>(backendApiPath(`/plugins/upload_archive`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'data' });
  }
}

export class PluginsAdminPluginCategoriesTemplatesApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** pluginCategories.templates.retrieve */
  async retrieve(requestOptions?: ApiRequestOptions): Promise<CategoryTemplateCatalog> {
    return this.client.request<CategoryTemplateCatalog>(backendApiPath(`/plugin_categories/templates`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** pluginCategories.templates.apply */
  async apply(templateCode: string, body: ApplyCategoryTemplateCommand, requestOptions?: ApiRequestOptions): Promise<CategoryTemplateApplyResult> {
    return this.client.request<CategoryTemplateApplyResult>(backendApiPath(`/plugin_categories/templates/${serializePathParameter(templateCode, { name: 'templateCode', style: 'simple', explode: false })}/apply`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export interface PluginsAdminPluginCategoriesPublicListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export class PluginsAdminPluginCategoriesPublicApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** pluginCategories.public.list */
  async list(params?: PluginsAdminPluginCategoriesPublicListParams, requestOptions?: ApiRequestOptions): Promise<{ items: PluginCategoryRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'lifecycle_status', value: params?.lifecycleStatus, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: PluginCategoryRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/plugin_categories/public`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** pluginCategories.public.import */
  async import(categoryCode: string, requestOptions?: ApiRequestOptions): Promise<PluginCategoryRecord> {
    return this.client.request<PluginCategoryRecord>(backendApiPath(`/plugin_categories/public/${serializePathParameter(categoryCode, { name: 'categoryCode', style: 'simple', explode: false })}/import`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }
}

export interface PluginsAdminPluginCategoriesListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export class PluginsAdminPluginCategoriesApi {
  private client: HttpClient;
  public readonly public: PluginsAdminPluginCategoriesPublicApi;
  public readonly templates: PluginsAdminPluginCategoriesTemplatesApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.public = new PluginsAdminPluginCategoriesPublicApi(client);
    this.templates = new PluginsAdminPluginCategoriesTemplatesApi(client);
  }


/** pluginCategories.list */
  async list(params?: PluginsAdminPluginCategoriesListParams, requestOptions?: ApiRequestOptions): Promise<{ items: PluginCategoryRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'lifecycle_status', value: params?.lifecycleStatus, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: PluginCategoryRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/plugin_categories`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** pluginCategories.create */
  async create(body: CreatePluginCategoryCommand, requestOptions?: ApiRequestOptions): Promise<PluginCategoryRecord> {
    return this.client.request<PluginCategoryRecord>(backendApiPath(`/plugin_categories`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** pluginCategories.update */
  async update(categoryCode: string, body: UpdatePluginCategoryCommand, requestOptions?: ApiRequestOptions): Promise<PluginCategoryRecord> {
    return this.client.request<PluginCategoryRecord>(backendApiPath(`/plugin_categories/${serializePathParameter(categoryCode, { name: 'categoryCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PATCH' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** pluginCategories.delete */
  async delete(categoryCode: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/plugin_categories/${serializePathParameter(categoryCode, { name: 'categoryCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }

/** pluginCategories.moveCategory */
  async moveCategory(categoryCode: string, body: MovePluginCategoryCommand, requestOptions?: ApiRequestOptions): Promise<SdkWorkCommandData> {
    return this.client.request<SdkWorkCommandData>(backendApiPath(`/plugin_categories/${serializePathParameter(categoryCode, { name: 'categoryCode', style: 'simple', explode: false })}/move_category`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'command' });
  }

/** pluginCategories.bulkStatus */
  async bulkStatus(body: SetPluginCategoriesStatusCommand, requestOptions?: ApiRequestOptions): Promise<PluginBulkSetStatusResult> {
    return this.client.request<PluginBulkSetStatusResult>(backendApiPath(`/plugin_categories/bulk_status`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'data' });
  }
}

export class PluginsAdminApi {
  public readonly pluginCategories: PluginsAdminPluginCategoriesApi;
  public readonly plugins: PluginsAdminPluginsApi;
  public readonly featuredShelves: PluginsAdminFeaturedShelvesApi;
  public readonly visibilityPolicy: PluginsAdminVisibilityPolicyApi;
  public readonly marketplace: PluginsAdminMarketplaceApi;
  public readonly dataTemplates: PluginsAdminDataTemplatesApi;

  constructor(client: HttpClient) {
    this.pluginCategories = new PluginsAdminPluginCategoriesApi(client);
    this.plugins = new PluginsAdminPluginsApi(client);
    this.featuredShelves = new PluginsAdminFeaturedShelvesApi(client);
    this.visibilityPolicy = new PluginsAdminVisibilityPolicyApi(client);
    this.marketplace = new PluginsAdminMarketplaceApi(client);
    this.dataTemplates = new PluginsAdminDataTemplatesApi(client);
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
