pub const LIVEZ: &str = "/livez";
pub const READYZ: &str = "/readyz";
pub const HEALTHZ: &str = "/healthz";

pub const PLUGINS_LIST: &str = "/app/v3/api/plugins";
pub const PLUGIN_RETRIEVE: &str = "/app/v3/api/plugins/{pluginKey}";
pub const CATEGORIES_LIST: &str = "/app/v3/api/plugin_categories";
pub const INSTALLATION_SYNC: &str = "/app/v3/api/plugin_installations/{hostId}";

/// Curated shelves, addressed by `?scope=plugin|skill|mcp|expert`.
pub const FEATURED_SHELVES: &str = "/app/v3/api/featured_shelves";
