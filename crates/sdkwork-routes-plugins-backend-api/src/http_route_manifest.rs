use sdkwork_plugins_contract::{
    PERM_ADMIN_CATEGORY_MANAGE, PERM_ADMIN_CATEGORY_READ, PERM_ADMIN_FEATURED_MANAGE,
    PERM_ADMIN_PLUGIN_MANAGE, PERM_ADMIN_PLUGIN_READ,
};
use sdkwork_web_core::{HttpMethod, HttpRoute, HttpRouteManifest, RateLimitTier};

const fn admin_route(
    method: HttpMethod,
    path: &'static str,
    operation_id: &'static str,
    permission: &'static str,
) -> HttpRoute {
    HttpRoute::dual_token(method, path, "plugins-admin", operation_id)
        .with_required_permission(permission)
}

const fn abuse_sensitive_admin_route(
    method: HttpMethod,
    path: &'static str,
    operation_id: &'static str,
    permission: &'static str,
) -> HttpRoute {
    HttpRoute::dual_token(method, path, "plugins-admin", operation_id)
        .with_rate_limit_tier(RateLimitTier::AuthCritical)
        .with_required_permission(permission)
}

const HTTP_ROUTES: &[HttpRoute] = &[
    admin_route(
        HttpMethod::Get,
        "/backend/v3/api/plugins/public",
        "marketplace.public.list",
        PERM_ADMIN_PLUGIN_READ,
    ),
    admin_route(
        HttpMethod::Post,
        "/backend/v3/api/plugins/public/{pluginKey}/import",
        "marketplace.public.import",
        PERM_ADMIN_PLUGIN_MANAGE,
    ),
    admin_route(
        HttpMethod::Post,
        "/backend/v3/api/plugins/public/{pluginKey}/publish",
        "marketplace.public.publish",
        PERM_ADMIN_PLUGIN_MANAGE,
    ),
    admin_route(
        HttpMethod::Post,
        "/backend/v3/api/plugins/public/{pluginKey}/unpublish",
        "marketplace.public.unpublish",
        PERM_ADMIN_PLUGIN_MANAGE,
    ),
    admin_route(
        HttpMethod::Get,
        "/backend/v3/api/plugins/public/publications",
        "marketplace.public.publications.list",
        PERM_ADMIN_PLUGIN_READ,
    ),
    admin_route(
        HttpMethod::Get,
        "/backend/v3/api/plugin_categories/public",
        "pluginCategories.public.list",
        PERM_ADMIN_CATEGORY_READ,
    ),
    admin_route(
        HttpMethod::Post,
        "/backend/v3/api/plugin_categories/public/{categoryCode}/import",
        "pluginCategories.public.import",
        PERM_ADMIN_CATEGORY_MANAGE,
    ),
    admin_route(
        HttpMethod::Get,
        "/backend/v3/api/plugin_categories/templates",
        "pluginCategories.templates.retrieve",
        PERM_ADMIN_CATEGORY_READ,
    ),
    admin_route(
        HttpMethod::Post,
        "/backend/v3/api/plugin_categories/templates/{templateCode}/apply",
        "pluginCategories.templates.apply",
        PERM_ADMIN_CATEGORY_MANAGE,
    ),
    admin_route(
        HttpMethod::Get,
        "/backend/v3/api/plugin_templates",
        "dataTemplates.retrieve",
        PERM_ADMIN_PLUGIN_READ,
    ),
    admin_route(
        HttpMethod::Post,
        "/backend/v3/api/plugin_templates/{templateCode}/apply",
        "dataTemplates.apply",
        PERM_ADMIN_PLUGIN_MANAGE,
    ),
    admin_route(
        HttpMethod::Get,
        "/backend/v3/api/plugins/featured_shelves/public",
        "featuredShelves.public.list",
        PERM_ADMIN_FEATURED_MANAGE,
    ),
    admin_route(
        HttpMethod::Post,
        "/backend/v3/api/plugins/featured_shelves/public/{shelfCode}/import",
        "featuredShelves.public.import",
        PERM_ADMIN_FEATURED_MANAGE,
    ),
    admin_route(
        HttpMethod::Put,
        "/backend/v3/api/plugins/featured_shelves/{scope}/{shelfCode}",
        "featuredShelves.update",
        PERM_ADMIN_FEATURED_MANAGE,
    ),
    admin_route(
        HttpMethod::Delete,
        "/backend/v3/api/plugins/featured_shelves/{scope}/{shelfCode}",
        "featuredShelves.delete",
        PERM_ADMIN_FEATURED_MANAGE,
    ),
    admin_route(
        HttpMethod::Get,
        "/backend/v3/api/plugin_categories",
        "pluginCategories.list",
        PERM_ADMIN_CATEGORY_READ,
    ),
    admin_route(
        HttpMethod::Post,
        "/backend/v3/api/plugin_categories",
        "pluginCategories.create",
        PERM_ADMIN_CATEGORY_MANAGE,
    ),
    admin_route(
        HttpMethod::Patch,
        "/backend/v3/api/plugin_categories/{categoryCode}",
        "pluginCategories.update",
        PERM_ADMIN_CATEGORY_MANAGE,
    ),
    abuse_sensitive_admin_route(
        HttpMethod::Delete,
        "/backend/v3/api/plugin_categories/{categoryCode}",
        "pluginCategories.delete",
        PERM_ADMIN_CATEGORY_MANAGE,
    ),
    admin_route(
        HttpMethod::Post,
        "/backend/v3/api/plugin_categories/{categoryCode}/move_category",
        "pluginCategories.moveCategory",
        PERM_ADMIN_CATEGORY_MANAGE,
    ),
    admin_route(
        HttpMethod::Post,
        "/backend/v3/api/plugin_categories/bulk_status",
        "pluginCategories.bulkStatus",
        PERM_ADMIN_CATEGORY_MANAGE,
    ),
    admin_route(
        HttpMethod::Get,
        "/backend/v3/api/plugins/featured_shelves",
        "featuredShelves.list",
        PERM_ADMIN_FEATURED_MANAGE,
    ),
    admin_route(
        HttpMethod::Get,
        "/backend/v3/api/plugins",
        "plugins.list",
        PERM_ADMIN_PLUGIN_READ,
    ),
    admin_route(
        HttpMethod::Get,
        "/backend/v3/api/plugins/summary",
        "plugins.summary.retrieve",
        PERM_ADMIN_PLUGIN_READ,
    ),
    admin_route(
        HttpMethod::Post,
        "/backend/v3/api/plugins",
        "plugins.create",
        PERM_ADMIN_PLUGIN_MANAGE,
    ),
    admin_route(
        HttpMethod::Get,
        "/backend/v3/api/plugins/visibility_policy",
        "visibilityPolicy.retrieve",
        PERM_ADMIN_PLUGIN_MANAGE,
    ),
    abuse_sensitive_admin_route(
        HttpMethod::Put,
        "/backend/v3/api/plugins/visibility_policy",
        "visibilityPolicy.update",
        PERM_ADMIN_PLUGIN_MANAGE,
    ),
    admin_route(
        HttpMethod::Put,
        "/backend/v3/api/plugins/{pluginKey}",
        "plugins.update",
        PERM_ADMIN_PLUGIN_MANAGE,
    ),
    abuse_sensitive_admin_route(
        HttpMethod::Delete,
        "/backend/v3/api/plugins/{pluginKey}",
        "plugins.delete",
        PERM_ADMIN_PLUGIN_MANAGE,
    ),
    admin_route(
        HttpMethod::Post,
        "/backend/v3/api/plugins/bulk_status",
        "plugins.bulkStatus",
        PERM_ADMIN_PLUGIN_MANAGE,
    ),
    admin_route(
        HttpMethod::Post,
        "/backend/v3/api/plugins/upload_archive",
        "plugins.uploadArchive",
        PERM_ADMIN_PLUGIN_MANAGE,
    ),
];

pub fn backend_route_manifest() -> HttpRouteManifest {
    HttpRouteManifest::new(HTTP_ROUTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The store-only archive upload is registered on the plugin collection
    /// with the plugin-manage permission, so the admin form can stage a ZIP
    /// before creating its plugin.
    #[test]
    fn upload_archive_route_is_registered_with_plugin_permission() {
        let manifest = backend_route_manifest();
        let route = manifest
            .match_route("POST", "/backend/v3/api/plugins/upload_archive")
            .expect("upload_archive route must be registered");
        assert_eq!("plugins.uploadArchive", route.operation_id);
        assert_eq!(Some(PERM_ADMIN_PLUGIN_MANAGE), route.required_permission,);
        assert_eq!(
            "/backend/v3/api/plugins/upload_archive",
            crate::paths::ADMIN_PLUGIN_UPLOAD_ARCHIVE
        );
    }

    /// The read-only summary route keeps the list operation's admin read
    /// permission and is matched statically ahead of `/plugins/{pluginKey}`.
    #[test]
    fn summarize_plugins_route_is_registered_with_plugin_read_permission() {
        let manifest = backend_route_manifest();
        let route = manifest
            .match_route("GET", "/backend/v3/api/plugins/summary")
            .expect("summary route must be registered");
        assert_eq!("plugins.summary.retrieve", route.operation_id);
        assert_eq!(Some(PERM_ADMIN_PLUGIN_READ), route.required_permission);
        assert_eq!(
            "/backend/v3/api/plugins/summary",
            crate::paths::ADMIN_PLUGINS_SUMMARY
        );
    }

    /// Every category CRUD route the admin UI calls must be registered with the
    /// operation id its OpenAPI operation declares, and every write keeps the
    /// `plugins.admin.category.manage` permission.
    #[test]
    fn category_routes_keep_their_operation_ids_and_permissions() {
        let manifest = backend_route_manifest();
        for (method, path, operation_id, permission) in [
            (
                "GET",
                "/backend/v3/api/plugin_categories",
                "pluginCategories.list",
                PERM_ADMIN_CATEGORY_READ,
            ),
            (
                "POST",
                "/backend/v3/api/plugin_categories",
                "pluginCategories.create",
                PERM_ADMIN_CATEGORY_MANAGE,
            ),
            (
                "PATCH",
                "/backend/v3/api/plugin_categories/{categoryCode}",
                "pluginCategories.update",
                PERM_ADMIN_CATEGORY_MANAGE,
            ),
            (
                "DELETE",
                "/backend/v3/api/plugin_categories/{categoryCode}",
                "pluginCategories.delete",
                PERM_ADMIN_CATEGORY_MANAGE,
            ),
            (
                "POST",
                "/backend/v3/api/plugin_categories/official/move_category",
                "pluginCategories.moveCategory",
                PERM_ADMIN_CATEGORY_MANAGE,
            ),
            (
                "GET",
                "/backend/v3/api/plugin_categories/templates",
                "pluginCategories.templates.retrieve",
                PERM_ADMIN_CATEGORY_READ,
            ),
            (
                "POST",
                "/backend/v3/api/plugin_categories/templates/{templateCode}/apply",
                "pluginCategories.templates.apply",
                PERM_ADMIN_CATEGORY_MANAGE,
            ),
            (
                "GET",
                "/backend/v3/api/plugin_templates",
                "dataTemplates.retrieve",
                PERM_ADMIN_PLUGIN_READ,
            ),
            (
                "POST",
                "/backend/v3/api/plugin_templates/{templateCode}/apply",
                "dataTemplates.apply",
                PERM_ADMIN_PLUGIN_MANAGE,
            ),
        ] {
            let route = manifest
                .match_route(method, path)
                .unwrap_or_else(|| panic!("{method} {path} must be registered"));
            assert_eq!(operation_id, route.operation_id, "{method} {path}");
            assert_eq!(
                Some(permission),
                route.required_permission,
                "{method} {path}"
            );
        }
    }

    /// The featured-shelf write routes belong to the plugin catalog segment,
    /// and keep the operation ids and permissions they already declared.
    #[test]
    fn featured_shelf_routes_keep_their_contract_under_the_plugins_segment() {
        let manifest = backend_route_manifest();
        for (method, path, operation_id, permission) in [
            (
                "PUT",
                "/backend/v3/api/plugins/featured_shelves/plugin/featured-picks",
                "featuredShelves.update",
                PERM_ADMIN_FEATURED_MANAGE,
            ),
            (
                "DELETE",
                "/backend/v3/api/plugins/featured_shelves/plugin/featured-picks",
                "featuredShelves.delete",
                PERM_ADMIN_FEATURED_MANAGE,
            ),
        ] {
            let route = manifest
                .match_route(method, path)
                .unwrap_or_else(|| panic!("{method} {path} must be registered"));
            assert_eq!(operation_id, route.operation_id, "{method} {path}");
            assert_eq!(
                Some(permission),
                route.required_permission,
                "{method} {path}"
            );
        }
    }

    /// The public-market publication routes keep the admin plugin manage/read
    /// permissions and operation ids their OpenAPI authority declares.
    #[test]
    fn public_market_publication_routes_keep_operation_ids_and_permissions() {
        let manifest = backend_route_manifest();
        for (method, path, operation_id, permission) in [
            (
                "POST",
                "/backend/v3/api/plugins/public/demo-plugin/publish",
                "marketplace.public.publish",
                PERM_ADMIN_PLUGIN_MANAGE,
            ),
            (
                "POST",
                "/backend/v3/api/plugins/public/demo-plugin/unpublish",
                "marketplace.public.unpublish",
                PERM_ADMIN_PLUGIN_MANAGE,
            ),
            (
                "GET",
                "/backend/v3/api/plugins/public/publications",
                "marketplace.public.publications.list",
                PERM_ADMIN_PLUGIN_READ,
            ),
        ] {
            let route = manifest
                .match_route(method, path)
                .unwrap_or_else(|| panic!("{method} {path} must be registered"));
            assert_eq!(operation_id, route.operation_id, "{method} {path}");
            assert_eq!(
                Some(permission),
                route.required_permission,
                "{method} {path}"
            );
        }
        assert_eq!(
            "/backend/v3/api/plugins/public/publications",
            crate::paths::ADMIN_PUBLIC_PLUGIN_PUBLICATIONS
        );
    }

    /// The path constants mirror the manifest, so a future GET route cannot
    /// fall back to the catalog-wide shared prefix.
    #[test]
    fn featured_shelf_path_constants_are_prefixed_with_the_plugins_segment() {
        assert_eq!(
            "/backend/v3/api/plugins/featured_shelves",
            crate::paths::ADMIN_FEATURED_SHELVES_LIST
        );
        assert_eq!(
            "/backend/v3/api/plugins/featured_shelves/{scope}/{shelfCode}",
            crate::paths::ADMIN_FEATURED_SHELF_UPSERT
        );
        assert_eq!(
            "/backend/v3/api/plugins/featured_shelves/{scope}/{shelfCode}",
            crate::paths::ADMIN_FEATURED_SHELF_DELETE
        );
    }
}
