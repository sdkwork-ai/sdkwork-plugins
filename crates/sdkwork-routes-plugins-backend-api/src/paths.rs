pub const LIVEZ: &str = "/livez";
pub const READYZ: &str = "/readyz";
pub const HEALTHZ: &str = "/healthz";

pub const ADMIN_CATEGORIES_LIST: &str = "/backend/v3/api/plugin_categories";
pub const ADMIN_PUBLIC_CATEGORIES_LIST: &str = "/backend/v3/api/plugin_categories/public";
pub const ADMIN_PUBLIC_CATEGORY_IMPORT: &str =
    "/backend/v3/api/plugin_categories/public/{categoryCode}/import";
pub const ADMIN_CATEGORY_TEMPLATES_RETRIEVE: &str =
    "/backend/v3/api/plugin_categories/templates";
pub const ADMIN_CATEGORY_TEMPLATE_APPLY: &str =
    "/backend/v3/api/plugin_categories/templates/{templateCode}/apply";
pub const ADMIN_DATA_TEMPLATES_RETRIEVE: &str = "/backend/v3/api/plugin_templates";
pub const ADMIN_DATA_TEMPLATE_APPLY: &str =
    "/backend/v3/api/plugin_templates/{templateCode}/apply";
pub const ADMIN_CATEGORY_CREATE: &str = "/backend/v3/api/plugin_categories";
pub const ADMIN_CATEGORY_UPDATE: &str = "/backend/v3/api/plugin_categories/{categoryCode}";
pub const ADMIN_CATEGORY_DELETE: &str = "/backend/v3/api/plugin_categories/{categoryCode}";
pub const ADMIN_CATEGORY_MOVE: &str =
    "/backend/v3/api/plugin_categories/{categoryCode}/move_category";

pub const ADMIN_PLUGINS_LIST: &str = "/backend/v3/api/plugins";
pub const ADMIN_PUBLIC_PLUGINS_LIST: &str = "/backend/v3/api/plugins/public";
pub const ADMIN_PUBLIC_PLUGIN_IMPORT: &str = "/backend/v3/api/plugins/public/{pluginKey}/import";
pub const ADMIN_PUBLIC_PLUGIN_PUBLISH: &str =
    "/backend/v3/api/plugins/public/{pluginKey}/publish";
pub const ADMIN_PUBLIC_PLUGIN_UNPUBLISH: &str =
    "/backend/v3/api/plugins/public/{pluginKey}/unpublish";
pub const ADMIN_PUBLIC_PLUGIN_PUBLICATIONS: &str =
    "/backend/v3/api/plugins/public/publications";
pub const ADMIN_PLUGINS_SUMMARY: &str = "/backend/v3/api/plugins/summary";
pub const ADMIN_PLUGINS_BULK_STATUS: &str = "/backend/v3/api/plugins/bulk_status";
pub const ADMIN_CATEGORIES_BULK_STATUS: &str = "/backend/v3/api/plugin_categories/bulk_status";
pub const ADMIN_PLUGIN_CREATE: &str = "/backend/v3/api/plugins";
pub const ADMIN_PLUGIN_UPLOAD_ARCHIVE: &str = "/backend/v3/api/plugins/upload_archive";
pub const ADMIN_PLUGIN_UPDATE: &str = "/backend/v3/api/plugins/{pluginKey}";
pub const ADMIN_PLUGIN_DELETE: &str = "/backend/v3/api/plugins/{pluginKey}";

pub const ADMIN_FEATURED_SHELVES_LIST: &str = "/backend/v3/api/plugins/featured_shelves";
pub const ADMIN_PUBLIC_FEATURED_SHELVES_LIST: &str =
    "/backend/v3/api/plugins/featured_shelves/public";
pub const ADMIN_PUBLIC_FEATURED_SHELF_IMPORT: &str =
    "/backend/v3/api/plugins/featured_shelves/public/{shelfCode}/import";
pub const ADMIN_FEATURED_SHELF_UPSERT: &str =
    "/backend/v3/api/plugins/featured_shelves/{scope}/{shelfCode}";
pub const ADMIN_FEATURED_SHELF_DELETE: &str =
    "/backend/v3/api/plugins/featured_shelves/{scope}/{shelfCode}";
pub const ADMIN_VISIBILITY_POLICY: &str = "/backend/v3/api/plugins/visibility_policy";
