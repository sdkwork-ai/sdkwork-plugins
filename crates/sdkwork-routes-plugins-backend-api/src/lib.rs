//! Admin HTTP surface for the SDKWork Plugins capability
//! (`/backend/v3/api/plugin_categories`, `/backend/v3/api/plugins`).
//!
//! Success bodies use the `SdkWorkApiResponse` envelope: lists return
//! `data.items` + `data.pageInfo`, creates return HTTP 201 with `data.item`,
//! upserts/updates return 200 with `data.item`, and deletes return HTTP 204
//! with no body.

pub mod archive;
mod handlers;
mod health;
pub mod http_route_manifest;
mod http_support;
mod list_query;
mod paths;
mod ports;
mod response;
mod web_bootstrap;

use std::sync::Arc;

use axum::{
    extract::{Extension, Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use sdkwork_intelligence_plugins_service::{PluginsRepository, PluginsService};
use sdkwork_web_core::{HttpRouteManifest, WebRequestContext};
use sqlx::PgPool;

pub use handlers::{
    apply_category_template, apply_data_template, create_category, create_plugin,
    default_category_record, default_plugin_record, delete_category, delete_featured_shelf,
    delete_plugin, import_public_category, import_public_featured_shelf, import_public_plugin,
    list_categories, list_featured_shelves_admin, list_plugins, list_public_categories,
    list_public_featured_shelves, list_public_plugin_publications, list_public_plugins,
    move_category, publish_public_plugin, retrieve_category_templates, retrieve_data_templates,
    set_categories_status, set_plugins_status, summarize_plugins, unpublish_public_plugin,
    update_category, update_plugin, upsert_featured_shelf, BulkSetStatusResult,
};
pub use health::DbReadinessCheck;
pub use http_route_manifest::backend_route_manifest;
pub use http_support::{resolve_tenant_id, TENANT_HEADER};
pub use list_query::SdkWorkListQuery;
pub use ports::PluginsBackendRequestContext;
pub use response::{
    finish_api_json, finish_created_api_json, finish_no_content, ok_json, ApiProblem, ApiResult,
};
pub use sdkwork_intelligence_plugins_service::SharedPluginsService;
pub use web_bootstrap::{
    plugins_backend_public_path_prefixes, wrap_router_with_web_framework,
    wrap_router_with_web_framework_from_env, PluginsBackendContextInjector,
};

#[derive(Clone)]
pub struct BackendState<R: PluginsRepository> {
    pub service: SharedPluginsService<R>,
    pub default_tenant_id: u64,
    pub readiness: Option<DbReadinessCheck>,
    /// Content-addressed store for ZIP archives uploaded through
    /// `pluginsAdmin.uploadArchive`, shared by the upload and create paths.
    pub archive_store: Arc<archive::PluginArchiveStore>,
}

/// Tenant policy update for the plugin catalog.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateVisibilityPolicyRequest {
    role_restriction_enabled: bool,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    expected_version: u64,
}

/// Tenant-wide bulk plugin status command (`POST .../plugins/bulk_status`).
///
/// `lifecycleStatus` is the target (`active` enables every disabled plugin,
/// `disabled` disables every active one); the source status is derived from
/// the target, never sent. `categoryCode` narrows the flip to one category.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetPluginsStatusRequest {
    lifecycle_status: sdkwork_plugins_contract::PluginLifecycleStatus,
    #[serde(default)]
    category_code: Option<String>,
}

/// Tenant-wide bulk category status command (`POST .../plugin_categories/bulk_status`).
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetCategoriesStatusRequest {
    lifecycle_status: sdkwork_plugins_contract::PluginLifecycleStatus,
}

/// Featured-shelf scope selector for the admin shelf listing.
#[derive(Debug, Default, serde::Deserialize)]
struct FeaturedShelfScopeQuery {
    scope: Option<String>,
}

fn business_routes<R>() -> Router<BackendState<R>>
where
    R: PluginsRepository + Clone + Send + Sync + 'static,
{
    Router::new()
        .route(paths::ADMIN_CATEGORIES_LIST, get(list_categories_handler))
        .route(
            paths::ADMIN_PUBLIC_CATEGORIES_LIST,
            get(list_public_categories_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_CATEGORY_IMPORT,
            post(import_public_category_handler),
        )
        .route(
            paths::ADMIN_CATEGORY_TEMPLATES_RETRIEVE,
            get(retrieve_category_templates_handler),
        )
        .route(
            paths::ADMIN_CATEGORY_TEMPLATE_APPLY,
            post(apply_category_template_handler),
        )
        .route(
            paths::ADMIN_DATA_TEMPLATES_RETRIEVE,
            get(retrieve_data_templates_handler),
        )
        .route(
            paths::ADMIN_DATA_TEMPLATE_APPLY,
            post(apply_data_template_handler),
        )
        .route(paths::ADMIN_CATEGORY_CREATE, post(create_category_handler))
        .route(paths::ADMIN_CATEGORY_UPDATE, patch(update_category_handler))
        .route(
            paths::ADMIN_CATEGORY_DELETE,
            delete(delete_category_handler),
        )
        .route(paths::ADMIN_CATEGORY_MOVE, post(move_category_handler))
        .route(
            paths::ADMIN_CATEGORIES_BULK_STATUS,
            post(set_categories_status_handler),
        )
        .route(paths::ADMIN_PLUGINS_LIST, get(list_plugins_handler))
        .route(
            paths::ADMIN_PUBLIC_PLUGINS_LIST,
            get(list_public_plugins_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_PLUGIN_IMPORT,
            post(import_public_plugin_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_PLUGIN_PUBLISH,
            post(publish_public_plugin_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_PLUGIN_UNPUBLISH,
            post(unpublish_public_plugin_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_PLUGIN_PUBLICATIONS,
            get(list_public_plugin_publications_handler),
        )
        .route(paths::ADMIN_PLUGINS_SUMMARY, get(summarize_plugins_handler))
        .route(
            paths::ADMIN_PLUGINS_BULK_STATUS,
            post(set_plugins_status_handler),
        )
        .route(
            paths::ADMIN_PLUGIN_UPLOAD_ARCHIVE,
            post(upload_plugin_archive_handler),
        )
        .route(
            paths::ADMIN_FEATURED_SHELVES_LIST,
            get(list_featured_shelves_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_FEATURED_SHELVES_LIST,
            get(list_public_featured_shelves_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_FEATURED_SHELF_IMPORT,
            post(import_public_featured_shelf_handler),
        )
        .route(paths::ADMIN_PLUGIN_CREATE, post(create_plugin_handler))
        .route(paths::ADMIN_PLUGIN_UPDATE, put(update_plugin_handler))
        .route(paths::ADMIN_PLUGIN_DELETE, delete(delete_plugin_handler))
        .route(
            paths::ADMIN_VISIBILITY_POLICY,
            get(get_visibility_policy_handler).put(update_visibility_policy_handler),
        )
        .route(
            paths::ADMIN_FEATURED_SHELF_UPSERT,
            put(upsert_featured_shelf_handler),
        )
        .route(
            paths::ADMIN_FEATURED_SHELF_DELETE,
            delete(delete_featured_shelf_handler),
        )
}

pub fn business_router<R>(state: BackendState<R>) -> Router
where
    R: PluginsRepository + Clone + Send + Sync + 'static,
{
    business_routes::<R>().with_state(state)
}

pub fn router<R>(state: BackendState<R>) -> Router
where
    R: PluginsRepository + Clone + Send + Sync + 'static,
{
    Router::new()
        .route(paths::LIVEZ, get(health::livez))
        .route(paths::READYZ, get(readyz_handler::<R>))
        .route(paths::HEALTHZ, get(healthz_handler::<R>))
        .merge(business_routes::<R>())
        .with_state(state)
}

async fn readyz_handler<R>(
    State(state): State<BackendState<R>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)>
where
    R: PluginsRepository + Send + Sync,
{
    health::readyz_with_state(state.readiness.clone()).await
}

async fn healthz_handler<R>(
    State(state): State<BackendState<R>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)>
where
    R: PluginsRepository + Send + Sync,
{
    health::healthz_with_state(state.readiness.clone()).await
}

fn resolve_request_tenant_id(
    ctx: &WebRequestContext,
    context: Option<&Extension<PluginsBackendRequestContext>>,
    default_tenant_id: u64,
) -> u64 {
    if let Some(principal) = ctx.principal() {
        return principal.tenant_id().parse().unwrap_or(default_tenant_id);
    }
    if let Some(extension) = context {
        return extension.0.tenant_id;
    }
    http_support::resolve_tenant_id_from_context(ctx, default_tenant_id)
}

fn resolve_request_organization_id(
    ctx: &WebRequestContext,
    context: Option<&Extension<PluginsBackendRequestContext>>,
) -> u64 {
    if let Some(principal) = ctx.principal() {
        return sdkwork_utils_rust::organization_scope_id(principal.organization_id()).unwrap_or(0);
    }
    context
        .map(|extension| extension.0.organization_id)
        .unwrap_or(0)
}

fn resolve_request_operator_id(
    ctx: &WebRequestContext,
    context: Option<&Extension<PluginsBackendRequestContext>>,
) -> u64 {
    if let Some(principal) = ctx.principal() {
        return principal.user_id().parse().unwrap_or(0);
    }
    context
        .and_then(|extension| extension.0.operator_id)
        .unwrap_or(0)
}

async fn list_categories_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<list_query::SdkWorkListQuery>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                handlers::list_categories(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    &query,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_public_categories_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<list_query::SdkWorkListQuery>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                handlers::list_public_categories(state.service.as_ref(), tenant_id, &query).await?,
            )
        }
        .await,
    )
}

async fn import_public_category_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path(category_code): axum::extract::Path<String>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            ok_json(
                handlers::import_public_category(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    category_code.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn retrieve_category_templates_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        handlers::retrieve_category_templates(state.service.as_ref()).await,
    )
}

async fn apply_category_template_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path(template_code): axum::extract::Path<String>,
    context: Option<Extension<PluginsBackendRequestContext>>,
    Json(body): Json<sdkwork_plugins_contract::ApplyCategoryTemplateCommand>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            Ok::<_, response::ApiProblem>(
                handlers::apply_category_template(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    template_code.as_str(),
                    body,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn retrieve_data_templates_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        handlers::retrieve_data_templates(state.service.as_ref()).await,
    )
}

async fn apply_data_template_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path(template_code): axum::extract::Path<String>,
    context: Option<Extension<PluginsBackendRequestContext>>,
    Json(body): Json<sdkwork_plugins_contract::ApplyDataTemplateCommand>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            Ok::<_, response::ApiProblem>(
                handlers::apply_data_template(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    template_code.as_str(),
                    body,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn create_category_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<PluginsBackendRequestContext>>,
    Json(body): Json<sdkwork_intelligence_plugins_service::CreatePluginCategoryCommand>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_created_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            ok_json(
                create_category(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    body,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn update_category_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path(category_code): axum::extract::Path<String>,
    context: Option<Extension<PluginsBackendRequestContext>>,
    Json(body): Json<sdkwork_intelligence_plugins_service::UpdatePluginCategoryCommand>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            ok_json(
                update_category(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    category_code.as_str(),
                    body,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn delete_category_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path(category_code): axum::extract::Path<String>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_no_content(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            delete_category(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                operator_id,
                category_code.as_str(),
            )
            .await?;
            Ok(())
        }
        .await,
    )
}

async fn move_category_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path(category_code): axum::extract::Path<String>,
    context: Option<Extension<PluginsBackendRequestContext>>,
    Json(body): Json<sdkwork_intelligence_plugins_service::MovePluginCategoryCommand>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            ok_json(
                move_category(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    category_code.as_str(),
                    body,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_plugins_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<list_query::SdkWorkListQuery>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                handlers::list_plugins(state.service.as_ref(), tenant_id, organization_id, &query)
                    .await?,
            )
        }
        .await,
    )
}

async fn list_public_plugins_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<list_query::SdkWorkListQuery>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(handlers::list_public_plugins(state.service.as_ref(), tenant_id, &query).await?)
        }
        .await,
    )
}

async fn import_public_plugin_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path(plugin_key): axum::extract::Path<String>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            ok_json(
                handlers::import_public_plugin(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    plugin_key.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn publish_public_plugin_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path(plugin_key): axum::extract::Path<String>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            ok_json(
                handlers::publish_public_plugin(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    plugin_key.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn unpublish_public_plugin_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path(plugin_key): axum::extract::Path<String>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                handlers::unpublish_public_plugin(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    plugin_key.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_public_plugin_publications_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                handlers::list_public_plugin_publications(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn summarize_plugins_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<list_query::PluginSummaryQuery>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                handlers::summarize_plugins(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    &query,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn get_visibility_policy_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                state
                    .service
                    .get_visibility_policy(tenant_id, organization_id)
                    .await?,
            )
        }
        .await,
    )
}

async fn update_visibility_policy_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<PluginsBackendRequestContext>>,
    Json(body): Json<UpdateVisibilityPolicyRequest>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            ok_json(
                state
                    .service
                    .update_visibility_policy(
                        tenant_id,
                        organization_id,
                        body.role_restriction_enabled,
                        body.expected_version,
                        operator_id,
                    )
                    .await?,
            )
        }
        .await,
    )
}

/// `POST /backend/v3/api/plugins/upload_archive`
///
/// Stores one ZIP archive and answers with its verified descriptor. No plugin
/// row is created: the admin form attaches the descriptor to the plugin it
/// creates with `pluginsAdmin.createPlugin`.
async fn upload_plugin_archive_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    _context: Option<Extension<PluginsBackendRequestContext>>,
    Json(body): Json<archive::UploadPluginArchiveCommand>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    let store = state.archive_store.clone();
    let file_name = body.file_name.clone();
    let stored = tokio::task::spawn_blocking(move || {
        archive::prepare_stored_archive(store.as_ref(), &body.archive)
    })
    .await
    .map_err(|error| {
        ApiProblem::internal_server_error(format!(
            "plugin archive preparation task failed: {error}"
        ))
    });
    let result = match stored {
        Ok(Ok(stored)) => Ok(archive::UploadedPluginArchive::from((
            file_name.as_str(),
            stored,
        ))),
        Ok(Err(error)) => Err(ApiProblem::from(error)),
        Err(problem) => Err(problem),
    };
    response::finish_api_json(&ctx, result)
}

async fn create_plugin_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<PluginsBackendRequestContext>>,
    Json(body): Json<sdkwork_intelligence_plugins_service::CreatePluginCommand>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_created_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            // An upload source must reference bytes stored through
            // `pluginsAdmin.uploadArchive`; a typed checksum alone is phantom.
            archive::ensure_uploaded_archive_stored(
                state.archive_store.as_ref(),
                body.source.as_ref(),
            )?;
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                handlers::create_plugin(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    body,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn update_plugin_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path(plugin_key): axum::extract::Path<String>,
    context: Option<Extension<PluginsBackendRequestContext>>,
    Json(body): Json<sdkwork_intelligence_plugins_service::UpdatePluginCommand>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            archive::ensure_uploaded_archive_stored(
                state.archive_store.as_ref(),
                body.source.as_ref(),
            )?;
            ok_json(
                handlers::update_plugin(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    plugin_key.as_str(),
                    body,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn set_plugins_status_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<PluginsBackendRequestContext>>,
    Json(body): Json<SetPluginsStatusRequest>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                handlers::set_plugins_status(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    body.lifecycle_status,
                    body.category_code.as_deref(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn set_categories_status_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<PluginsBackendRequestContext>>,
    Json(body): Json<SetCategoriesStatusRequest>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                handlers::set_categories_status(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    body.lifecycle_status,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_featured_shelves_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<FeaturedShelfScopeQuery>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let scope = query.scope.as_deref().unwrap_or("plugin");
            ok_json(
                handlers::list_featured_shelves_admin(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    scope,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_public_featured_shelves_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<list_query::PublicFeaturedShelfListQuery>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let scope = query.scope.as_deref().unwrap_or("plugin");
            ok_json(
                handlers::list_public_featured_shelves(
                    state.service.as_ref(),
                    tenant_id,
                    scope,
                    &query.pagination,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn import_public_featured_shelf_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path(shelf_code): axum::extract::Path<String>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            ok_json(
                handlers::import_public_featured_shelf(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    "plugin",
                    shelf_code.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn upsert_featured_shelf_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path((scope, shelf_code)): axum::extract::Path<(String, String)>,
    context: Option<Extension<PluginsBackendRequestContext>>,
    Json(mut body): Json<sdkwork_intelligence_plugins_service::UpsertFeaturedShelfCommand>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let operator_id = resolve_request_operator_id(&ctx, context.as_ref());
            // The path names the shelf, so the body cannot redirect the write to
            // another one: the two must agree.
            body.scope = scope;
            if !body.shelf_code.is_empty() && body.shelf_code != shelf_code {
                return Err(ApiProblem::bad_request(
                    "shelfCode in the body must match the path".to_string(),
                ));
            }
            body.shelf_code = shelf_code;
            ok_json(
                handlers::upsert_featured_shelf(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    operator_id,
                    body,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn delete_featured_shelf_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path((scope, shelf_code)): axum::extract::Path<(String, String)>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_no_content(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            handlers::delete_featured_shelf(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                scope.as_str(),
                shelf_code.as_str(),
            )
            .await?;
            Ok(())
        }
        .await,
    )
}

async fn delete_plugin_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    axum::extract::Path(plugin_key): axum::extract::Path<String>,
    context: Option<Extension<PluginsBackendRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_no_content(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            handlers::delete_plugin(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                plugin_key.as_str(),
            )
            .await?;
            Ok(())
        }
        .await,
    )
}

pub fn build_router<R>(service: Arc<PluginsService<R>>, default_tenant_id: u64) -> Router
where
    R: PluginsRepository + Clone + Send + Sync + 'static,
{
    router(BackendState {
        service,
        default_tenant_id,
        readiness: None,
        archive_store: Arc::new(archive::PluginArchiveStore::from_env()),
    })
}

pub fn build_router_with_readiness<R>(
    service: Arc<PluginsService<R>>,
    default_tenant_id: u64,
    pool: PgPool,
) -> Router
where
    R: PluginsRepository + Clone + Send + Sync + 'static,
{
    router(BackendState {
        service,
        default_tenant_id,
        readiness: Some(DbReadinessCheck::new(pool)),
        archive_store: Arc::new(archive::PluginArchiveStore::from_env()),
    })
}

pub async fn build_router_with_web_framework_from_env<R>(
    service: Arc<PluginsService<R>>,
    default_tenant_id: u64,
    pool: PgPool,
) -> Router
where
    R: PluginsRepository + Clone + Send + Sync + 'static,
{
    wrap_router_with_web_framework_from_env(build_router_with_readiness(
        service,
        default_tenant_id,
        pool,
    ))
    .await
}

pub fn gateway_route_manifest() -> HttpRouteManifest {
    backend_route_manifest()
}

pub async fn gateway_mount_business<R>(
    service: Arc<PluginsService<R>>,
    default_tenant_id: u64,
) -> Router
where
    R: PluginsRepository + Clone + Send + Sync + 'static,
{
    wrap_router_with_web_framework_from_env(business_router(BackendState {
        service,
        default_tenant_id,
        readiness: None,
        archive_store: Arc::new(archive::PluginArchiveStore::from_env()),
    }))
    .await
}

pub async fn gateway_mount<R>(
    service: Arc<PluginsService<R>>,
    default_tenant_id: u64,
    pool: PgPool,
) -> Router
where
    R: PluginsRepository + Clone + Send + Sync + 'static,
{
    build_router_with_web_framework_from_env(service, default_tenant_id, pool).await
}

#[cfg(test)]
mod request_scope_tests {
    use super::{
        resolve_request_operator_id, resolve_request_organization_id, resolve_request_tenant_id,
    };
    use crate::PluginsBackendRequestContext;
    use axum::Extension;
    use sdkwork_web_core::{
        ServerRequestId, WebApiSurface, WebAuthMode, WebRequestContext, WebRequestPrincipal,
        WebTransportFacts,
    };

    fn context(principal: Option<WebRequestPrincipal>) -> WebRequestContext {
        WebRequestContext {
            request_id: ServerRequestId("plugin-scope-test".to_owned()),
            api_surface: WebApiSurface::BackendApi,
            auth_mode: WebAuthMode::DualToken,
            principal,
            transport: WebTransportFacts {
                path: "/backend/v3/api/plugins".to_owned(),
                method: "GET".to_owned(),
                auth_token_present: true,
                access_token_present: true,
                api_key_present: false,
                ingress_token_present: false,
                oauth_bearer_present: false,
                agent_token_present: false,
            },
            locale: None,
            client_kind: None,
            operation: None,
            trace_id: None,
            idempotency_key: None,
        }
    }

    #[test]
    fn verified_principal_scope_wins_over_an_injected_backend_context() {
        let authenticated = context(Some(
            WebRequestPrincipal::builder()
                .tenant_id("100002")
                .organization_id(Some("42".to_owned()))
                .user_id("77")
                .app_id("sdkwork-plugins")
                .build(),
        ));
        let stale = Extension(PluginsBackendRequestContext {
            tenant_id: 1,
            organization_id: 9,
            operator_id: Some(8),
        });
        assert_eq!(
            resolve_request_tenant_id(&authenticated, Some(&stale), 7),
            100_002
        );
        assert_eq!(
            resolve_request_organization_id(&authenticated, Some(&stale)),
            42
        );
        assert_eq!(
            resolve_request_operator_id(&authenticated, Some(&stale)),
            77
        );

        let internal = context(None);
        let supplied = Extension(PluginsBackendRequestContext {
            tenant_id: 5,
            organization_id: 17,
            operator_id: Some(6),
        });
        assert_eq!(resolve_request_tenant_id(&internal, Some(&supplied), 7), 5);
        assert_eq!(
            resolve_request_organization_id(&internal, Some(&supplied)),
            17
        );
        assert_eq!(resolve_request_operator_id(&internal, Some(&supplied)), 6);
        assert_eq!(resolve_request_organization_id(&internal, None), 0);
        assert_eq!(resolve_request_operator_id(&internal, None), 0);
    }
}
