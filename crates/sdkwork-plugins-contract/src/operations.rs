//! Operation ids for the SDKWork Plugins HTTP surfaces.
//!
//! Backend-api (admin) operations use the `pluginsAdmin` resource prefix; the
//! app-api marketplace surface uses the `plugins` prefix.

pub const OP_ADMIN_LIST_CATEGORIES: &str = "pluginsAdmin.listCategories";
pub const OP_ADMIN_CREATE_CATEGORY: &str = "pluginsAdmin.createCategory";
pub const OP_ADMIN_UPDATE_CATEGORY: &str = "pluginsAdmin.updateCategory";
pub const OP_ADMIN_DELETE_CATEGORY: &str = "pluginsAdmin.deleteCategory";
pub const OP_ADMIN_MOVE_CATEGORY: &str = "pluginsAdmin.moveCategory";
pub const OP_ADMIN_LIST_PLUGINS: &str = "pluginsAdmin.listPlugins";
pub const OP_ADMIN_SUMMARIZE_PLUGINS: &str = "pluginsAdmin.summarizePlugins";
pub const OP_ADMIN_CREATE_PLUGIN: &str = "pluginsAdmin.createPlugin";
/// Store-only ZIP archive upload for the Backend API admin form; the returned
/// descriptor is attached to a plugin created separately.
pub const OP_ADMIN_UPLOAD_ARCHIVE: &str = "pluginsAdmin.uploadArchive";
pub const OP_ADMIN_UPDATE_PLUGIN: &str = "pluginsAdmin.updatePlugin";
pub const OP_ADMIN_DELETE_PLUGIN: &str = "pluginsAdmin.deletePlugin";
pub const OP_ADMIN_SET_PLUGINS_STATUS: &str = "pluginsAdmin.setPluginsStatus";
pub const OP_ADMIN_SET_CATEGORIES_STATUS: &str = "pluginsAdmin.setCategoriesStatus";
/// Read-only public-market plugin listing (tenant-global tier of the verified tenant).
pub const OP_ADMIN_LIST_PUBLIC_PLUGINS: &str = "pluginsAdmin.listPublicPlugins";
/// Clones one public-market plugin into the caller's organization.
pub const OP_ADMIN_IMPORT_PUBLIC_PLUGIN: &str = "pluginsAdmin.importPublicPlugin";
/// Publishes one organization-owned plugin to the tenant-global public market.
pub const OP_ADMIN_PUBLISH_PUBLIC_PLUGIN: &str = "pluginsAdmin.publishPublicPlugin";
/// Unpublishes one organization-owned plugin from the public market.
pub const OP_ADMIN_UNPUBLISH_PUBLIC_PLUGIN: &str = "pluginsAdmin.unpublishPublicPlugin";
/// Lists the caller organization's active public-market publications.
pub const OP_ADMIN_LIST_PUBLIC_PLUGIN_PUBLICATIONS: &str =
    "pluginsAdmin.listPublicPluginPublications";
/// Read-only public-market plugin category listing (tenant-global tier).
pub const OP_ADMIN_LIST_PUBLIC_CATEGORIES: &str = "pluginsAdmin.listPublicCategories";
/// Backend-maintained industry category template catalog.
pub const OP_ADMIN_RETRIEVE_CATEGORY_TEMPLATES: &str =
    "pluginsAdmin.categoryTemplates.retrieve";
/// Initializes one industry category template into the caller's login scope.
pub const OP_ADMIN_APPLY_CATEGORY_TEMPLATE: &str = "pluginsAdmin.categoryTemplates.apply";
/// Clones one public-market plugin category into the caller's organization.
pub const OP_ADMIN_IMPORT_PUBLIC_CATEGORY: &str = "pluginsAdmin.importPublicCategory";
/// Read-only public-market featured shelf listing (tenant-global tier).
pub const OP_ADMIN_LIST_PUBLIC_FEATURED_SHELVES: &str = "pluginsAdmin.featuredShelves.listPublic";
/// Clones one public-market featured shelf into the caller's organization.
pub const OP_ADMIN_IMPORT_PUBLIC_FEATURED_SHELF: &str = "pluginsAdmin.featuredShelves.importPublic";

pub const OP_APP_LIST_PLUGINS: &str = "plugins.list";
pub const OP_APP_RETRIEVE_PLUGIN: &str = "plugins.retrieve";
pub const OP_APP_LIST_CATEGORIES: &str = "plugins.listCategories";
pub const OP_APP_SYNC_INSTALLATION: &str = "plugins.syncInstallation";
