//! Operation ids for the SDKWork Plugins HTTP surfaces.
//!
//! Backend-api (admin) and app-api operations use their domain resource
//! prefixes: `marketplace`, `plugins`, `pluginCategories`,
//! `pluginInstallations`, `featuredShelves`, `visibilityPolicy`, and
//! `dataTemplates`.

pub const OP_ADMIN_LIST_CATEGORIES: &str = "pluginCategories.list";
pub const OP_ADMIN_CREATE_CATEGORY: &str = "pluginCategories.create";
pub const OP_ADMIN_UPDATE_CATEGORY: &str = "pluginCategories.update";
pub const OP_ADMIN_DELETE_CATEGORY: &str = "pluginCategories.delete";
pub const OP_ADMIN_MOVE_CATEGORY: &str = "pluginCategories.moveCategory";
pub const OP_ADMIN_LIST_PLUGINS: &str = "plugins.list";
pub const OP_ADMIN_SUMMARIZE_PLUGINS: &str = "plugins.summary.retrieve";
pub const OP_ADMIN_CREATE_PLUGIN: &str = "plugins.create";
/// Store-only ZIP archive upload for the Backend API admin form; the returned
/// descriptor is attached to a plugin created separately.
pub const OP_ADMIN_UPLOAD_ARCHIVE: &str = "plugins.uploadArchive";
pub const OP_ADMIN_UPDATE_PLUGIN: &str = "plugins.update";
pub const OP_ADMIN_DELETE_PLUGIN: &str = "plugins.delete";
pub const OP_ADMIN_SET_PLUGINS_STATUS: &str = "plugins.bulkStatus";
pub const OP_ADMIN_SET_CATEGORIES_STATUS: &str = "pluginCategories.bulkStatus";
/// Read-only public-market plugin listing (tenant-global tier of the verified tenant).
pub const OP_ADMIN_LIST_PUBLIC_PLUGINS: &str = "marketplace.public.list";
/// Clones one public-market plugin into the caller's organization.
pub const OP_ADMIN_IMPORT_PUBLIC_PLUGIN: &str = "marketplace.public.import";
/// Publishes one organization-owned plugin to the tenant-global public market.
pub const OP_ADMIN_PUBLISH_PUBLIC_PLUGIN: &str = "marketplace.public.publish";
/// Unpublishes one organization-owned plugin from the public market.
pub const OP_ADMIN_UNPUBLISH_PUBLIC_PLUGIN: &str = "marketplace.public.unpublish";
/// Lists the caller organization's active public-market publications.
pub const OP_ADMIN_LIST_PUBLIC_PLUGIN_PUBLICATIONS: &str =
    "marketplace.public.publications.list";
/// Read-only public-market plugin category listing (tenant-global tier).
pub const OP_ADMIN_LIST_PUBLIC_CATEGORIES: &str = "pluginCategories.public.list";
/// Backend-maintained industry category template catalog.
pub const OP_ADMIN_RETRIEVE_CATEGORY_TEMPLATES: &str =
    "pluginCategories.templates.retrieve";
/// Initializes one industry category template into the caller's login scope.
pub const OP_ADMIN_APPLY_CATEGORY_TEMPLATE: &str = "pluginCategories.templates.apply";
/// Clones one public-market plugin category into the caller's organization.
pub const OP_ADMIN_IMPORT_PUBLIC_CATEGORY: &str = "pluginCategories.public.import";
/// Read-only public-market featured shelf listing (tenant-global tier).
pub const OP_ADMIN_LIST_PUBLIC_FEATURED_SHELVES: &str = "featuredShelves.public.list";
/// Clones one public-market featured shelf into the caller's organization.
pub const OP_ADMIN_IMPORT_PUBLIC_FEATURED_SHELF: &str = "featuredShelves.public.import";

pub const OP_APP_LIST_PLUGINS: &str = "marketplace.list";
pub const OP_APP_RETRIEVE_PLUGIN: &str = "marketplace.retrieve";
pub const OP_APP_LIST_CATEGORIES: &str = "pluginCategories.list";
pub const OP_APP_SYNC_INSTALLATION: &str = "pluginInstallations.update";
