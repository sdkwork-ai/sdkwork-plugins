use std::collections::{BTreeMap, HashMap, HashSet};

use sdkwork_plugins_contract::{
    normalize_allowed_role_codes, PluginArtifactSource, PluginCategoryRecord,
    PluginImplementationType, PluginInstallStatus, PluginLifecycleStatus,
    PluginMarketplaceMetadata, PluginRecord, PluginVisibility,
};
use sdkwork_utils_rust::{is_blank, trim};

use crate::commands::{
    CreatePluginCategoryCommand, CreatePluginCommand, UpdatePluginCategoryCommand,
    UpdatePluginCommand,
};
use crate::{PluginsResult, PluginsServiceError};

const ENTITY_KEY_PATTERN: &str = r"^[a-z0-9][a-z0-9_-]{1,127}$";
const ROLE_CODE_PATTERN: &str = r"^[a-z][a-z0-9_.-]{0,127}$";
const SHA256_PATTERN: &str = r"^[0-9a-f]{64}$";
const GIT_REPOSITORY_URL_PATTERN: &str =
    r"^https://[A-Za-z0-9][A-Za-z0-9.-]*(?::[0-9]{1,5})?/[^\s]+$";
const GIT_REF_PATTERN: &str = r"^[A-Za-z0-9._/-]+$";
const DEFAULT_VERSION_LABEL: &str = "0.0.1";
const MAX_ROLE_CODES: usize = 64;
const MAX_TAGS: usize = 64;
const MAX_TAG_LENGTH: usize = 64;

/// Deepest supported category level (a root category is level 1).
pub const MAX_CATEGORY_DEPTH: usize = 5;
const MAX_CATEGORY_TAGS: usize = 20;
const MAX_CATEGORY_TAG_LENGTH: usize = 64;
const MAX_CATEGORY_ATTRIBUTES: usize = 50;
const MAX_ATTRIBUTE_KEY_LENGTH: usize = 64;
const MAX_ATTRIBUTE_VALUE_LENGTH: usize = 512;

pub fn validate_category_code(category_code: &str) -> PluginsResult<()> {
    validate_entity_key(category_code, "category_code")
}

pub fn validate_plugin_key(plugin_key: &str) -> PluginsResult<()> {
    validate_entity_key(plugin_key, "plugin_key")
}

pub fn validate_entity_key(value: &str, field: &str) -> PluginsResult<()> {
    let normalized = trim(value);
    let valid = regex_lite::Regex::new(ENTITY_KEY_PATTERN)
        .map_err(|error| PluginsServiceError::Repository(error.to_string()))?
        .is_match(&normalized);
    if !valid {
        return Err(PluginsServiceError::InvalidArgument(format!(
            "{field} must match {ENTITY_KEY_PATTERN}: {value}"
        )));
    }
    Ok(())
}

fn require_name(name: &str, field: &str) -> PluginsResult<()> {
    if is_blank(Some(trim(name).as_str())) {
        return Err(PluginsServiceError::InvalidArgument(format!(
            "{field} must not be empty"
        )));
    }
    Ok(())
}

fn validate_manifest(manifest: &serde_json::Value) -> PluginsResult<()> {
    if !manifest.is_object() {
        return Err(PluginsServiceError::InvalidArgument(
            "manifest must be a json object".to_string(),
        ));
    }
    Ok(())
}

fn validate_tags(tags: &[String]) -> PluginsResult<()> {
    if tags.len() > MAX_TAGS {
        return Err(PluginsServiceError::InvalidArgument(
            "tags cannot contain more than 64 entries".to_string(),
        ));
    }
    for tag in tags {
        let normalized = trim(tag);
        if normalized.is_empty() {
            return Err(PluginsServiceError::InvalidArgument(
                "tags must not contain empty entries".to_string(),
            ));
        }
        if normalized.len() > MAX_TAG_LENGTH {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "tag must be at most {MAX_TAG_LENGTH} characters: {tag}"
            )));
        }
    }
    Ok(())
}

fn validate_role_codes(role_codes: &[String]) -> PluginsResult<()> {
    if role_codes.len() > MAX_ROLE_CODES {
        return Err(PluginsServiceError::InvalidArgument(
            "allowed_role_codes cannot contain more than 64 entries".to_string(),
        ));
    }
    let role_code_pattern = regex_lite::Regex::new(ROLE_CODE_PATTERN)
        .map_err(|error| PluginsServiceError::Repository(error.to_string()))?;
    for code in role_codes {
        if !role_code_pattern.is_match(&trim(code)) {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "invalid allowed role code: {code}"
            )));
        }
    }
    Ok(())
}

fn validate_drive_uri(drive_uri: &str) -> PluginsResult<()> {
    let drive_uri_pattern = regex_lite::Regex::new(r"^drive://spaces/[^/]+/nodes/[^/]+$")
        .map_err(|error| PluginsServiceError::Repository(error.to_string()))?;
    if !drive_uri_pattern.is_match(&trim(drive_uri)) {
        return Err(PluginsServiceError::InvalidArgument(
            "drive_uri must be drive://spaces/{spaceId}/nodes/{nodeId}".to_string(),
        ));
    }
    Ok(())
}

fn validate_artifact_source(source: &PluginArtifactSource) -> PluginsResult<()> {
    match source {
        PluginArtifactSource::DriveFile {
            drive_uri,
            checksum_sha256,
            ..
        } => {
            validate_drive_uri(drive_uri)?;
            let checksum_pattern = regex_lite::Regex::new(SHA256_PATTERN)
                .map_err(|error| PluginsServiceError::Repository(error.to_string()))?;
            if !checksum_pattern.is_match(checksum_sha256) {
                return Err(PluginsServiceError::InvalidArgument(
                    "checksum_sha256 must be 64 lowercase hexadecimal characters".to_string(),
                ));
            }
        }
        PluginArtifactSource::DriveDirectory { drive_uri } => {
            validate_drive_uri(drive_uri)?;
        }
        PluginArtifactSource::Upload {
            storage_key,
            checksum_sha256,
            size_bytes,
        } => {
            if !sdkwork_plugins_contract::is_valid_archive_storage_key(storage_key) {
                return Err(PluginsServiceError::InvalidArgument(
                    "storage_key must be the archive's lowercase sha256 followed by .zip"
                        .to_string(),
                ));
            }
            let checksum_pattern = regex_lite::Regex::new(SHA256_PATTERN)
                .map_err(|error| PluginsServiceError::Repository(error.to_string()))?;
            if !checksum_pattern.is_match(checksum_sha256) {
                return Err(PluginsServiceError::InvalidArgument(
                    "checksum_sha256 must be 64 lowercase hexadecimal characters".to_string(),
                ));
            }
            if storage_key != &format!("{checksum_sha256}.zip") {
                return Err(PluginsServiceError::InvalidArgument(
                    "storage_key must be the checksum_sha256 followed by .zip".to_string(),
                ));
            }
            if *size_bytes == 0
                || *size_bytes > sdkwork_plugins_contract::MAX_UPLOADED_ARCHIVE_BYTES
            {
                return Err(PluginsServiceError::InvalidArgument(format!(
                    "size_bytes must be between 1 and {}",
                    sdkwork_plugins_contract::MAX_UPLOADED_ARCHIVE_BYTES
                )));
            }
        }
        PluginArtifactSource::Git {
            repository_url,
            repository_path,
            git_ref,
        } => {
            let url_pattern = regex_lite::Regex::new(GIT_REPOSITORY_URL_PATTERN)
                .map_err(|error| PluginsServiceError::Repository(error.to_string()))?;
            let normalized_url = trim(repository_url);
            if normalized_url.len() > 2048 || !url_pattern.is_match(&normalized_url) {
                return Err(PluginsServiceError::InvalidArgument(
                    "repository_url must be an absolute https URL without credentials".to_string(),
                ));
            }
            let normalized_path = trim(repository_path);
            if normalized_path.is_empty() || normalized_path.len() > 1024 {
                return Err(PluginsServiceError::InvalidArgument(
                    "repository_path must contain 1 to 1024 characters".to_string(),
                ));
            }
            if normalized_path.starts_with('/')
                || normalized_path.contains('\\')
                || normalized_path.chars().any(char::is_control)
            {
                return Err(PluginsServiceError::InvalidArgument(
                    "repository_path must be a relative POSIX path".to_string(),
                ));
            }
            if normalized_path != "." {
                for segment in normalized_path.split('/') {
                    if segment.is_empty() || segment == "." || segment == ".." {
                        return Err(PluginsServiceError::InvalidArgument(
                            "repository_path must not contain empty, '.', or '..' segments"
                                .to_string(),
                        ));
                    }
                }
            }
            if let Some(value) = git_ref {
                let normalized_ref = trim(value);
                let ref_pattern = regex_lite::Regex::new(GIT_REF_PATTERN)
                    .map_err(|error| PluginsServiceError::Repository(error.to_string()))?;
                if normalized_ref.is_empty()
                    || normalized_ref.len() > 255
                    || !ref_pattern.is_match(&normalized_ref)
                    || normalized_ref == "@"
                    || normalized_ref.contains("..")
                    || normalized_ref.starts_with('/')
                    || normalized_ref.ends_with('/')
                    || normalized_ref.contains("//")
                {
                    return Err(PluginsServiceError::InvalidArgument(
                        "git_ref must be a safe branch, tag, or commit id".to_string(),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn validate_marketplace_metadata(metadata: &PluginMarketplaceMetadata) -> PluginsResult<()> {
    let catalog_url = metadata.catalog_url.trim();
    if catalog_url.is_empty()
        || !(catalog_url.starts_with("https://") || catalog_url.starts_with("http://"))
    {
        return Err(PluginsServiceError::InvalidArgument(
            "marketplaceMetadata.catalogUrl must be an absolute http(s) URL".to_string(),
        ));
    }
    if metadata.provider.trim().is_empty() {
        return Err(PluginsServiceError::InvalidArgument(
            "marketplaceMetadata.provider must not be empty".to_string(),
        ));
    }
    if metadata
        .categories
        .iter()
        .any(|value| value.trim().is_empty())
    {
        return Err(PluginsServiceError::InvalidArgument(
            "marketplaceMetadata.categories must not contain empty values".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_category_record(record: &PluginCategoryRecord) -> PluginsResult<()> {
    validate_category_code(record.category_code.as_str())?;
    require_name(record.name.as_str(), "category name")?;
    validate_localized_map("name_locales", &record.name_locales)?;
    validate_localized_map("description_locales", &record.description_locales)?;
    if let Some(icon_ref) = record.icon_ref.as_deref() {
        validate_drive_uri(icon_ref)?;
    }
    validate_category_taxonomy(&record.tags, &record.attributes)
}

fn validate_category_taxonomy(
    tags: &[String],
    attributes: &BTreeMap<String, String>,
) -> PluginsResult<()> {
    if tags.len() > MAX_CATEGORY_TAGS {
        return Err(PluginsServiceError::InvalidArgument(format!(
            "category tags cannot contain more than {MAX_CATEGORY_TAGS} entries"
        )));
    }
    for tag in tags {
        let normalized = trim(tag.as_str());
        if normalized.is_empty() {
            return Err(PluginsServiceError::InvalidArgument(
                "category tags must not contain empty entries".to_string(),
            ));
        }
        if normalized.chars().count() > MAX_CATEGORY_TAG_LENGTH {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "category tag must be at most {MAX_CATEGORY_TAG_LENGTH} characters: {tag}"
            )));
        }
    }
    if attributes.len() > MAX_CATEGORY_ATTRIBUTES {
        return Err(PluginsServiceError::InvalidArgument(format!(
            "category attributes cannot contain more than {MAX_CATEGORY_ATTRIBUTES} entries"
        )));
    }
    for (key, value) in attributes {
        let normalized_key = trim(key.as_str());
        if normalized_key.is_empty() {
            return Err(PluginsServiceError::InvalidArgument(
                "category attribute keys must not be empty".to_string(),
            ));
        }
        if normalized_key.chars().count() > MAX_ATTRIBUTE_KEY_LENGTH {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "category attribute key must be at most {MAX_ATTRIBUTE_KEY_LENGTH} characters: {key}"
            )));
        }
        if value.chars().count() > MAX_ATTRIBUTE_VALUE_LENGTH {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "category attribute {key} must be at most {MAX_ATTRIBUTE_VALUE_LENGTH} characters"
            )));
        }
    }
    Ok(())
}

/// Trims tags, drops empty entries and removes case-insensitive duplicates
/// while keeping the operator's original spelling and order.
pub fn normalize_category_tags(tags: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut normalized = Vec::new();
    for tag in tags {
        let value = trim(tag.as_str());
        if value.is_empty() {
            continue;
        }
        if seen.insert(value.to_lowercase()) {
            normalized.push(value);
        }
    }
    normalized
}

/// Trims attribute keys and values and drops rows without a key.
pub fn normalize_category_attributes(
    attributes: BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    attributes
        .into_iter()
        .map(|(key, value)| (trim(key.as_str()), trim(value.as_str())))
        .filter(|(key, _)| !key.is_empty())
        .collect()
}

/// Validates one placement decision against the loaded registry.
///
/// `category_id` is `0` for a create. The walk rejects self-parenting, unknown
/// parents, cycles (including moving a node under its own descendant) and any
/// placement deeper than [`MAX_CATEGORY_DEPTH`].
pub fn validate_category_placement(
    categories: &[PluginCategoryRecord],
    category_code: &str,
    category_id: i64,
    parent_id: i64,
) -> PluginsResult<()> {
    if parent_id == 0 {
        return Ok(());
    }
    if category_id != 0 && parent_id == category_id {
        return Err(PluginsServiceError::InvalidArgument(
            "a category cannot be its own parent".to_string(),
        ));
    }
    let by_id = categories
        .iter()
        .map(|record| (record.id, record))
        .collect::<HashMap<_, _>>();
    let Some(parent) = by_id.get(&parent_id) else {
        return Err(PluginsServiceError::InvalidArgument(format!(
            "parent category {parent_id} does not exist"
        )));
    };
    if parent.category_code == category_code {
        return Err(PluginsServiceError::InvalidArgument(
            "a category cannot be its own parent".to_string(),
        ));
    }

    let mut depth = 1usize;
    let mut cursor = Some(parent_id);
    let mut visited = HashSet::new();
    while let Some(current) = cursor {
        if !visited.insert(current) {
            return Err(PluginsServiceError::InvalidArgument(
                "the category hierarchy contains a cycle".to_string(),
            ));
        }
        if category_id != 0 && current == category_id {
            return Err(PluginsServiceError::InvalidArgument(
                "a category cannot be moved under its own descendant".to_string(),
            ));
        }
        let node = by_id.get(&current).ok_or_else(|| {
            PluginsServiceError::InvalidArgument(format!(
                "parent category {current} does not exist"
            ))
        })?;
        if node.parent_id == 0 {
            break;
        }
        depth += 1;
        cursor = Some(node.parent_id);
    }
    if depth + 1 > MAX_CATEGORY_DEPTH {
        return Err(PluginsServiceError::InvalidArgument(format!(
            "category hierarchy cannot be deeper than {MAX_CATEGORY_DEPTH} levels"
        )));
    }
    Ok(())
}

/// Returns every descendant id of `category_id`, breadth-first.
pub fn descendant_category_ids(categories: &[PluginCategoryRecord], category_id: i64) -> Vec<i64> {
    let mut descendants = Vec::new();
    let mut frontier = vec![category_id];
    while let Some(parent) = frontier.pop() {
        for record in categories
            .iter()
            .filter(|record| record.parent_id == parent)
        {
            descendants.push(record.id);
            frontier.push(record.id);
        }
    }
    descendants
}

pub fn validate_plugin_record(record: &PluginRecord) -> PluginsResult<()> {
    validate_plugin_key(record.plugin_key.as_str())?;
    require_name(record.name.as_str(), "name")?;
    validate_localized_map("name_locales", &record.name_locales)?;
    validate_localized_map("description_locales", &record.description_locales)?;
    validate_localized_map("featured_title_locales", &record.featured_title_locales)?;
    validate_localized_map(
        "featured_description_locales",
        &record.featured_description_locales,
    )?;
    if is_blank(Some(trim(record.version_label.as_str()).as_str())) {
        return Err(PluginsServiceError::InvalidArgument(
            "version_label must not be empty".to_string(),
        ));
    }
    validate_manifest(&record.manifest)?;
    if let Some(source) = record.source.as_ref() {
        validate_artifact_source(source)?;
    }
    if let Some(metadata) = record.marketplace_metadata.as_ref() {
        validate_marketplace_metadata(metadata)?;
    }
    validate_tags(&record.tags)?;
    validate_role_codes(&record.allowed_role_codes)?;
    validate_implementation_type(record.implementation_type)?;
    validate_visibility(record.visibility)?;
    validate_install_status(record.install_status)?;
    validate_lifecycle_status(record.lifecycle_status)?;
    Ok(())
}

pub fn validate_implementation_type(kind: PluginImplementationType) -> PluginsResult<()> {
    match kind {
        PluginImplementationType::SdkworkNative
        | PluginImplementationType::RigRust
        | PluginImplementationType::OpenaiAgents
        | PluginImplementationType::Langchain
        | PluginImplementationType::Langgraph
        | PluginImplementationType::Crewai
        | PluginImplementationType::Autogen
        | PluginImplementationType::SemanticKernel
        | PluginImplementationType::Custom => Ok(()),
    }
}

pub fn validate_visibility(visibility: PluginVisibility) -> PluginsResult<()> {
    match visibility {
        PluginVisibility::Private
        | PluginVisibility::Organization
        | PluginVisibility::Tenant
        | PluginVisibility::Public => Ok(()),
    }
}

pub fn validate_install_status(status: PluginInstallStatus) -> PluginsResult<()> {
    match status {
        PluginInstallStatus::Available
        | PluginInstallStatus::Installed
        | PluginInstallStatus::Disabled => Ok(()),
    }
}

pub fn validate_lifecycle_status(status: PluginLifecycleStatus) -> PluginsResult<()> {
    match status {
        PluginLifecycleStatus::Draft
        | PluginLifecycleStatus::Active
        | PluginLifecycleStatus::Disabled
        | PluginLifecycleStatus::Archived => Ok(()),
        PluginLifecycleStatus::Deleted => Err(PluginsServiceError::InvalidArgument(
            "lifecycle_status cannot be set to deleted through the write API".to_string(),
        )),
    }
}

pub fn category_record_from_create(
    _tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    command: &CreatePluginCategoryCommand,
) -> PluginsResult<PluginCategoryRecord> {
    validate_localized_map("name_locales", &command.name_locales)?;
    validate_localized_map("description_locales", &command.description_locales)?;
    let lifecycle_status = command
        .lifecycle_status
        .unwrap_or(PluginLifecycleStatus::Active);
    let record = PluginCategoryRecord {
        id: 0,
        uuid: String::new(),
        organization_id,
        category_code: trim(command.category_code.as_str()),
        name: trim(command.name.as_str()),
        description: command.description.clone(),
        name_locales: command.name_locales.clone(),
        description_locales: command.description_locales.clone(),
        parent_id: command.parent_id.unwrap_or(0),
        sort_order: command.sort_order.unwrap_or(0),
        icon_ref: command
            .icon_ref
            .as_deref()
            .map(trim)
            .filter(|value| !value.is_empty()),
        tags: normalize_category_tags(&command.tags),
        attributes: normalize_category_attributes(command.attributes.clone()),
        lifecycle_status,
        version: 0,
        created_at: String::new(),
        updated_at: String::new(),
    };
    validate_category_record(&record)?;
    validate_lifecycle_status(lifecycle_status)?;
    let _ = operator_id;
    Ok(record)
}

/// Applies one partial category update to the stored record.
///
/// The category code is the identity and stays untouched; every other
/// writeable field is replaced only when the command carries it, and the
/// merged record is re-validated so a partial update can never persist state
/// the create path would reject.
pub fn apply_category_update(
    record: &mut PluginCategoryRecord,
    command: &UpdatePluginCategoryCommand,
) -> PluginsResult<()> {
    if let Some(name) = command.name.as_ref() {
        record.name = trim(name.as_str());
    }
    if let Some(description) = command.description.as_ref() {
        let normalized = trim(description.as_str());
        record.description = if is_blank(Some(normalized.as_str())) {
            None
        } else {
            Some(normalized)
        };
    }
    if let Some(name_locales) = command.name_locales.as_ref() {
        validate_localized_map("name_locales", name_locales)?;
        record.name_locales = name_locales.clone();
    }
    if let Some(description_locales) = command.description_locales.as_ref() {
        validate_localized_map("description_locales", description_locales)?;
        record.description_locales = description_locales.clone();
    }
    if let Some(parent_id) = command.parent_id {
        record.parent_id = parent_id;
    }
    if let Some(icon_ref) = command.icon_ref.as_ref() {
        let normalized = trim(icon_ref.as_str());
        record.icon_ref = if normalized.is_empty() {
            None
        } else {
            Some(normalized)
        };
    }
    if let Some(tags) = command.tags.as_ref() {
        record.tags = normalize_category_tags(tags);
    }
    if let Some(attributes) = command.attributes.as_ref() {
        record.attributes = normalize_category_attributes(attributes.clone());
    }
    if let Some(sort_order) = command.sort_order {
        record.sort_order = sort_order;
    }
    if let Some(lifecycle_status) = command.lifecycle_status {
        validate_lifecycle_status(lifecycle_status)?;
        record.lifecycle_status = lifecycle_status;
    }
    validate_category_record(record)
}

pub fn plugin_record_from_create(
    _tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    command: &CreatePluginCommand,
) -> PluginsResult<PluginRecord> {
    validate_localized_map("name_locales", &command.name_locales)?;
    validate_localized_map("description_locales", &command.description_locales)?;
    validate_localized_map("featured_title_locales", &command.featured_title_locales)?;
    validate_localized_map(
        "featured_description_locales",
        &command.featured_description_locales,
    )?;
    let record = PluginRecord {
        id: 0,
        uuid: String::new(),
        // The catalog scopes `organization`/`private` rows by these two columns,
        // so a created plugin must carry the caller's organization and owner
        // instead of the 0/0 sentinel (which would hide it from every caller
        // except the tenant-level scope).
        organization_id,
        owner_user_id: operator_id,
        plugin_key: trim(command.plugin_key.as_str()),
        name: trim(command.name.as_str()),
        description: command.description.clone(),
        name_locales: command.name_locales.clone(),
        description_locales: command.description_locales.clone(),
        icon_url: command.icon_url.clone(),
        usage_count: 0,
        featured: command.featured,
        featured_order: command.featured_order,
        featured_title_locales: command.featured_title_locales.clone(),
        featured_description_locales: command.featured_description_locales.clone(),
        featured_image_url: command.featured_image_url.clone(),
        category_id: command.category_id,
        category_code: command
            .category_code
            .as_deref()
            .map(trim)
            .filter(|value| !value.is_empty()),
        version_label: command
            .version_label
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(DEFAULT_VERSION_LABEL)
            .to_string(),
        provider: command
            .provider
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
        implementation_type: command.implementation_type,
        visibility: command.visibility.unwrap_or(PluginVisibility::Tenant),
        manifest: command
            .manifest
            .clone()
            .unwrap_or_else(|| serde_json::json!({})),
        source: command.source.clone(),
        marketplace_metadata: command.marketplace_metadata.clone(),
        // Admin-created plugins are not catalog rows: the registry facts and
        // their child collections are owned by the catalog importer.
        catalog_provider: "sdkwork".to_string(),
        catalog_url: None,
        catalog_page_url: None,
        owner_login: None,
        npm_package: None,
        tarball_url: None,
        repository_url: None,
        repository_path: None,
        repository_ref: None,
        registry_version: None,
        added_on: None,
        stars_count: 0,
        stars_checked_at: None,
        downloads_count: 0,
        downloads_start: None,
        downloads_end: None,
        downloads_checked_at: None,
        is_deprecated: false,
        replaced_by_catalog_url: None,
        catalog_revision: None,
        install_target: None,
        install_targets: Vec::new(),
        media: Vec::new(),
        capabilities: Vec::new(),
        capability_red_lines: Vec::new(),
        install_status: PluginInstallStatus::Available,
        tags: normalize_tags(&command.tags),
        allowed_role_codes: normalize_allowed_role_codes(&command.allowed_role_codes),
        lifecycle_status: PluginLifecycleStatus::Active,
        version: 0,
        created_at: String::new(),
        updated_at: String::new(),
    };
    validate_plugin_record(&record)?;
    Ok(record)
}

pub fn validate_update_command(command: &UpdatePluginCommand) -> PluginsResult<()> {
    if let Some(name) = command.name.as_deref() {
        require_name(name, "name")?;
    }
    for (field, value) in [
        ("name_locales", command.name_locales.as_ref()),
        ("description_locales", command.description_locales.as_ref()),
        (
            "featured_title_locales",
            command.featured_title_locales.as_ref(),
        ),
        (
            "featured_description_locales",
            command.featured_description_locales.as_ref(),
        ),
    ] {
        if let Some(value) = value {
            validate_localized_map(field, value)?;
        }
    }
    if let Some(manifest) = command.manifest.as_ref() {
        validate_manifest(manifest)?;
    }
    if let Some(source) = command.source.as_ref() {
        validate_artifact_source(source)?;
    }
    if let Some(metadata) = command.marketplace_metadata.as_ref() {
        validate_marketplace_metadata(metadata)?;
    }
    if let Some(tags) = command.tags.as_ref() {
        validate_tags(tags)?;
    }
    if let Some(role_codes) = command.allowed_role_codes.as_ref() {
        validate_role_codes(role_codes)?;
    }
    if let Some(status) = command.lifecycle_status {
        validate_lifecycle_status(status)?;
    }
    Ok(())
}

/// Applies a validated partial update onto the stored record.
pub fn apply_update(record: &mut PluginRecord, command: &UpdatePluginCommand) {
    if let Some(value) = command.name.as_deref() {
        record.name = trim(value);
    }
    if let Some(value) = command.description.as_ref() {
        record.description = Some(value.clone());
    }
    if let Some(value) = command.name_locales.as_ref() {
        record.name_locales = value.clone();
    }
    if let Some(value) = command.description_locales.as_ref() {
        record.description_locales = value.clone();
    }
    if let Some(value) = command.icon_url.as_ref() {
        record.icon_url = normalized_optional_text(value);
    }
    if let Some(value) = command.featured {
        record.featured = value;
    }
    if let Some(value) = command.featured_order {
        record.featured_order = value;
    }
    if let Some(value) = command.featured_title_locales.as_ref() {
        record.featured_title_locales = value.clone();
    }
    if let Some(value) = command.featured_description_locales.as_ref() {
        record.featured_description_locales = value.clone();
    }
    if let Some(value) = command.featured_image_url.as_ref() {
        record.featured_image_url = normalized_optional_text(value);
    }
    if let Some(value) = command.category_id {
        record.category_id = Some(value);
    }
    if let Some(value) = command.category_code.as_deref() {
        let normalized = trim(value);
        record.category_code = if normalized.is_empty() {
            None
        } else {
            Some(normalized)
        };
    }
    if let Some(value) = command.version_label.as_deref() {
        let normalized = value.trim();
        if !normalized.is_empty() {
            record.version_label = normalized.to_string();
        }
    }
    if let Some(value) = command.provider.as_deref() {
        let normalized = value.trim();
        record.provider = if normalized.is_empty() {
            None
        } else {
            Some(normalized.to_string())
        };
    }
    if let Some(value) = command.implementation_type {
        record.implementation_type = value;
    }
    if let Some(value) = command.visibility {
        record.visibility = value;
    }
    if let Some(value) = command.manifest.as_ref() {
        record.manifest = value.clone();
    }
    if let Some(value) = command.source.as_ref() {
        record.source = Some(value.clone());
    }
    if let Some(value) = command.marketplace_metadata.as_ref() {
        record.marketplace_metadata = Some(value.clone());
    }
    if let Some(value) = command.install_status {
        record.install_status = value;
    }
    if let Some(value) = command.tags.as_ref() {
        record.tags = normalize_tags(value);
    }
    if let Some(value) = command.allowed_role_codes.as_ref() {
        record.allowed_role_codes = normalize_allowed_role_codes(value);
    }
    if let Some(value) = command.lifecycle_status {
        record.lifecycle_status = value;
    }
}

fn normalized_optional_text(value: &str) -> Option<String> {
    let normalized = value.trim();
    if normalized.is_empty() {
        None
    } else {
        Some(normalized.to_string())
    }
}

fn validate_localized_map(field: &str, value: &serde_json::Value) -> PluginsResult<()> {
    if !value.is_object()
        || value
            .as_object()
            .is_some_and(|entries| entries.values().any(|entry| !entry.is_string()))
    {
        return Err(PluginsServiceError::InvalidArgument(format!(
            "{field} must be an object of locale keys to strings"
        )));
    }
    Ok(())
}

fn normalize_tags(values: &[String]) -> Vec<String> {
    values
        .iter()
        .map(|value| trim(value))
        .filter(|value| !value.is_empty())
        .collect()
}

/// The catalog scopes curation can target.
pub const FEATURED_SCOPES: [&str; 4] = ["plugin", "skill", "mcp", "expert"];

/// The presentation kinds a shelf can declare.
pub const FEATURED_KINDS: [&str; 2] = ["item", "collection"];

/// Validate one shelf before it is stored.
///
/// A shelf is either one placement or a collection, so `kind` and the member
/// count must agree: an `item` shelf holds exactly one member, a `collection`
/// holds at least one. Member keys are unique and non-empty, because they are
/// the only handle the owning catalog resolves.
pub fn validate_featured_shelf_command(
    command: &crate::UpsertFeaturedShelfCommand,
) -> PluginsResult<()> {
    if !FEATURED_SCOPES.contains(&command.scope.as_str()) {
        return Err(PluginsServiceError::InvalidArgument(format!(
            "unsupported featured scope: {}",
            command.scope
        )));
    }
    validate_entity_key(&command.shelf_code, "shelfCode")?;
    if !FEATURED_KINDS.contains(&command.kind.as_str()) {
        return Err(PluginsServiceError::InvalidArgument(format!(
            "unsupported featured kind: {}",
            command.kind
        )));
    }
    if command.title.trim().is_empty() {
        return Err(PluginsServiceError::InvalidArgument(
            "featured shelf title is required".to_string(),
        ));
    }
    if command.kind == "item" && command.members.len() != 1 {
        return Err(PluginsServiceError::InvalidArgument(
            "an item shelf holds exactly one member".to_string(),
        ));
    }
    if command.members.is_empty() {
        return Err(PluginsServiceError::InvalidArgument(
            "a featured shelf needs at least one member".to_string(),
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    for member in &command.members {
        validate_entity_key(&member.item_key, "itemKey")?;
        if !seen.insert(member.item_key.as_str()) {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "duplicate featured member: {}",
                member.item_key
            )));
        }
    }
    if let Some(visibility) = command.visibility.as_deref() {
        if !["private", "organization", "tenant", "public"].contains(&visibility) {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "unsupported featured visibility: {visibility}"
            )));
        }
    }
    Ok(())
}
