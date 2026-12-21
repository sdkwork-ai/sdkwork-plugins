//! Marketplace HTTP surface for the SDKWork Plugins capability
//! (`/app/v3/api/plugins`, `/app/v3/api/plugin_categories`). Catalog records
//! carry ranked install targets; the client's Host executes installation and
//! synchronizes confirmed outcomes to `/app/v3/api/plugin_installations/{hostId}`.
//!
//! Success bodies use the `SdkWorkApiResponse` envelope: lists return
//! `data.items` + `data.pageInfo`, resources return `data.item`.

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
    routing::{get, put},
    Json, Router,
};
use sdkwork_intelligence_plugins_service::{PluginsRepository, PluginsService};
use sdkwork_web_core::{HttpRouteManifest, WebRequestContext};
use sqlx::PgPool;

pub use handlers::{
    list_categories, list_featured_shelves, list_plugins_with_roles,
    retrieve_plugin_with_roles, sync_installation_with_roles,
};
pub use health::DbReadinessCheck;
pub use http_route_manifest::app_route_manifest;
pub use http_support::{resolve_tenant_id, TENANT_HEADER};
pub use list_query::SdkWorkListQuery;
pub use ports::PluginsAppRequestContext;
pub use response::{finish_api_json, ok_json, ApiProblem, ApiResult};
pub use sdkwork_intelligence_plugins_service::SharedPluginsService;
pub use web_bootstrap::{
    plugins_public_path_prefixes, wrap_router_with_web_framework,
    wrap_router_with_web_framework_from_env, PluginsAppContextInjector,
};

#[derive(Clone)]
pub struct AppState<R: PluginsRepository> {
    pub service: SharedPluginsService<R>,
    pub default_tenant_id: u64,
    pub readiness: Option<DbReadinessCheck>,
}

fn business_routes<R>() -> Router<AppState<R>>
where
    R: PluginsRepository + Clone + Send + Sync + 'static,
{
    Router::new()
        .route(paths::PLUGINS_LIST, get(list_plugins_handler))
        .route(paths::PLUGIN_RETRIEVE, get(retrieve_plugin_handler))
        .route(paths::CATEGORIES_LIST, get(list_categories_handler))
        .route(paths::FEATURED_SHELVES, get(featured_shelves_handler))
        .route(paths::INSTALLATION_SYNC, put(sync_installation_handler))
}

pub fn business_router<R>(state: AppState<R>) -> Router
where
    R: PluginsRepository + Clone + Send + Sync + 'static,
{
    business_routes::<R>().with_state(state)
}

pub fn router<R>(state: AppState<R>) -> Router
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
    State(state): State<AppState<R>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)>
where
    R: PluginsRepository + Send + Sync,
{
    health::readyz_with_state(state.readiness.clone()).await
}

async fn healthz_handler<R>(
    State(state): State<AppState<R>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)>
where
    R: PluginsRepository + Send + Sync,
{
    health::healthz_with_state(state.readiness.clone()).await
}

fn resolve_request_tenant_id(
    ctx: &WebRequestContext,
    context: Option<&Extension<PluginsAppRequestContext>>,
    default_tenant_id: u64,
) -> u64 {
    if let Some(principal) = ctx.principal() {
        return principal
            .tenant_id()
            .parse()
            .unwrap_or(default_tenant_id);
    }
    if let Some(extension) = context {
        return extension.0.tenant_id;
    }
    http_support::resolve_tenant_id_from_context(ctx, default_tenant_id)
}

/// Caller identities the marketplace visibility scope keys on: the organization
/// scope (`0` is the tenant-level sentinel) and the actor user id. Both fall
/// back to `0` when the verified context carries no organization or principal.
/// The verified request principal is authoritative; an injected extension is
/// used only for principal-less internal calls.
fn resolve_request_scope(
    ctx: &WebRequestContext,
    context: Option<&Extension<PluginsAppRequestContext>>,
) -> (u64, u64) {
    if let Some(principal) = ctx.principal() {
        let organization_id =
            sdkwork_utils_rust::organization_scope_id(principal.organization_id()).unwrap_or(0);
        let user_id = principal.user_id().parse().unwrap_or(0);
        return (organization_id, user_id);
    }
    let app_context = context.map(|extension| &extension.0);
    let organization_id = app_context
        .and_then(|app_context| app_context.organization_id)
        .unwrap_or(0);
    let user_id = app_context
        .and_then(|app_context| app_context.actor_id)
        .unwrap_or(0);
    (organization_id, user_id)
}

/// Role codes of the authenticated viewer; empty when no context was injected.
fn resolve_viewer_role_codes(
    ctx: &WebRequestContext,
    context: Option<&Extension<PluginsAppRequestContext>>,
) -> Vec<String> {
    if let Some(principal) = ctx.principal() {
        return principal.role_codes().to_vec();
    }
    context
        .map(|extension| extension.0.viewer_role_codes.clone())
        .unwrap_or_default()
}

async fn list_plugins_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<PluginsAppRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let (organization_id, user_id) = resolve_request_scope(&ctx, context.as_ref());
            let viewer_role_codes = resolve_viewer_role_codes(&ctx, context.as_ref());
            ok_json(
                handlers::list_plugins_with_roles(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    user_id,
                    &query,
                    &viewer_role_codes,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn retrieve_plugin_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    axum::extract::Path(plugin_key): axum::extract::Path<String>,
    context: Option<Extension<PluginsAppRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let (organization_id, user_id) = resolve_request_scope(&ctx, context.as_ref());
            let viewer_role_codes = resolve_viewer_role_codes(&ctx, context.as_ref());
            ok_json(
                handlers::retrieve_plugin_with_roles(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    user_id,
                    plugin_key.as_str(),
                    &viewer_role_codes,
                )
                .await?,
            )
        }
        .await,
    )
}

/// Query of the featured-shelves route: which catalog's curation to return.
#[derive(Debug, Default, serde::Deserialize)]
struct FeaturedScopeQuery {
    /// A curated catalog scope; the plugins catalog is the default.
    scope: Option<String>,
}

/// The curated catalog a featured request asks for: the plugins catalog unless
/// the caller names another scope.
fn featured_scope(query: &FeaturedScopeQuery) -> &str {
    query.scope.as_deref().unwrap_or("plugin")
}

async fn featured_shelves_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    context: Option<Extension<PluginsAppRequestContext>>,
    Query(query): Query<FeaturedScopeQuery>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let (organization_id, user_id) = resolve_request_scope(&ctx, context.as_ref());
            let viewer_role_codes = resolve_viewer_role_codes(&ctx, context.as_ref());
            let scope = featured_scope(&query);
            ok_json(
                handlers::list_featured_shelves(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    user_id,
                    scope,
                    &viewer_role_codes,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_categories_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<PluginsAppRequestContext>>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let (organization_id, _) = resolve_request_scope(&ctx, context.as_ref());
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

async fn sync_installation_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    context: Option<Extension<PluginsAppRequestContext>>,
    axum::extract::Path(host_id): axum::extract::Path<String>,
    Json(command): Json<sdkwork_plugins_contract::PluginInstallationSyncCommand>,
) -> Response
where
    R: PluginsRepository + Send + Sync,
{
    response::finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let (organization_id, user_id) = resolve_request_scope(&ctx, context.as_ref());
            let viewer_role_codes = resolve_viewer_role_codes(&ctx, context.as_ref());
            ok_json(handlers::sync_installation_with_roles(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                user_id,
                &host_id,
                command,
                &viewer_role_codes,
            )
            .await?)
        }
        .await,
    )
}

/// Default tenant for the marketplace surface when no verified context
/// provides one; overridable through `SDKWORK_PLUGINS_TENANT_ID`.
pub fn default_marketplace_tenant_id() -> u64 {
    std::env::var("SDKWORK_PLUGINS_TENANT_ID")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(100_001)
}

/// Assembly entrypoint required by the plugins export contract: mounts the
/// full health + business router for the marketplace surface.
pub fn build_router<R>(service: Arc<PluginsService<R>>) -> Router
where
    R: PluginsRepository + Clone + Send + Sync + 'static,
{
    router(AppState {
        service,
        default_tenant_id: default_marketplace_tenant_id(),
        readiness: None,
    })
}

pub fn build_router_with_tenant<R>(
    service: Arc<PluginsService<R>>,
    default_tenant_id: u64,
) -> Router
where
    R: PluginsRepository + Clone + Send + Sync + 'static,
{
    router(AppState {
        service,
        default_tenant_id,
        readiness: None,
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
    router(AppState {
        service,
        default_tenant_id,
        readiness: Some(DbReadinessCheck::new(pool)),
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
    app_route_manifest()
}

pub async fn gateway_mount_business<R>(
    service: Arc<PluginsService<R>>,
    default_tenant_id: u64,
) -> Router
where
    R: PluginsRepository + Clone + Send + Sync + 'static,
{
    wrap_router_with_web_framework_from_env(business_router(AppState {
        service,
        default_tenant_id,
        readiness: None,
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
mod tests {
    use super::*;

    #[test]
    fn featured_shelves_default_to_the_plugins_catalog() {
        assert_eq!(featured_scope(&FeaturedScopeQuery::default()), "plugin");
        assert_eq!(
            featured_scope(&FeaturedScopeQuery { scope: Some("skill".to_string()) }),
            "skill"
        );
    }
}

#[cfg(test)]
mod request_scope_tests {
    use super::{resolve_request_scope, resolve_request_tenant_id, resolve_viewer_role_codes};
    use crate::PluginsAppRequestContext;
    use axum::Extension;
    use sdkwork_web_core::{
        ServerRequestId, WebApiSurface, WebAuthMode, WebRequestContext, WebRequestPrincipal,
        WebTransportFacts,
    };

    fn context(principal: Option<WebRequestPrincipal>) -> WebRequestContext {
        WebRequestContext {
            request_id: ServerRequestId("plugin-app-scope-test".to_owned()),
            api_surface: WebApiSurface::AppApi,
            auth_mode: WebAuthMode::DualToken,
            principal,
            transport: WebTransportFacts {
                path: "/app/v3/api/plugins".to_owned(),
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

    fn extension(
        tenant_id: u64,
        organization_id: Option<u64>,
        actor_id: Option<u64>,
        role_codes: &[&str],
    ) -> Extension<PluginsAppRequestContext> {
        Extension(PluginsAppRequestContext {
            tenant_id,
            actor_id,
            organization_id,
            session_id: Some("stale-session".to_owned()),
            viewer_role_codes: role_codes.iter().map(|value| (*value).to_owned()).collect(),
        })
    }

    #[test]
    fn verified_organization_principal_wins_over_a_stale_injected_context() {
        let authenticated = context(Some(
            WebRequestPrincipal::builder()
                .tenant_id("100002")
                .organization_id(Some("42".to_owned()))
                .user_id("77")
                .role_codes(vec!["org_admin".to_owned()])
                .app_id("sdkwork-plugins")
                .build(),
        ));
        let stale = extension(1, Some(9), Some(8), &["stale_role"]);
        assert_eq!(
            resolve_request_tenant_id(&authenticated, Some(&stale), 7),
            100_002
        );
        assert_eq!(
            resolve_request_scope(&authenticated, Some(&stale)),
            (42, 77)
        );
        assert_eq!(
            resolve_viewer_role_codes(&authenticated, Some(&stale)),
            vec!["org_admin".to_owned()]
        );
    }

    #[test]
    fn verified_tenant_principal_binds_the_zero_sentinel_and_keeps_the_actor() {
        for organization_id in [None, Some("0".to_owned())] {
            let authenticated = context(Some(
                WebRequestPrincipal::builder()
                    .tenant_id("100002")
                    .organization_id(organization_id)
                    .user_id("77")
                    .role_codes(vec!["member".to_owned()])
                    .app_id("sdkwork-plugins")
                    .build(),
            ));
            let stale = extension(1, Some(9), Some(8), &["stale_role"]);
            assert_eq!(
                resolve_request_tenant_id(&authenticated, Some(&stale), 7),
                100_002
            );
            assert_eq!(
                resolve_request_scope(&authenticated, Some(&stale)),
                (0, 77)
            );
            assert_eq!(
                resolve_viewer_role_codes(&authenticated, Some(&stale)),
                vec!["member".to_owned()]
            );
        }
    }

    #[test]
    fn principal_less_internal_calls_use_the_supplied_context_and_defaults() {
        let internal = context(None);
        let supplied = extension(5, Some(17), Some(6), &["internal_role"]);
        assert_eq!(
            resolve_request_tenant_id(&internal, Some(&supplied), 7),
            5
        );
        assert_eq!(
            resolve_request_scope(&internal, Some(&supplied)),
            (17, 6)
        );
        assert_eq!(
            resolve_viewer_role_codes(&internal, Some(&supplied)),
            vec!["internal_role".to_owned()]
        );
        assert_eq!(resolve_request_scope(&internal, None), (0, 0));
        assert!(resolve_viewer_role_codes(&internal, None).is_empty());
        assert_eq!(resolve_request_tenant_id(&internal, None, 7), 7);
    }
}
