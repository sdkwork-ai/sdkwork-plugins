use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::enums::{
    PluginImplementationType, PluginInstallStatus, PluginLifecycleStatus, PluginVisibility,
};

fn empty_json_object() -> serde_json::Value {
    serde_json::json!({})
}

/// Catalog provider of a plugin that predates the catalog columns: SDKWork
/// authored the record itself.
fn default_catalog_provider() -> String {
    "sdkwork".to_string()
}

/// Upper bound of one uploaded plugin archive, measured on the decoded ZIP
/// bytes. Mirrors the Skills archive bound: the archive travels as base64
/// inside a JSON body under the framework request cap, so the decoded limit
/// stays at 10 MiB and oversize answers stay an explicit operation error.
pub const MAX_UPLOADED_ARCHIVE_BYTES: u64 = 10 * 1024 * 1024;

/// Whether `value` is the storage key of an uploaded archive: the archive's
/// lowercase hexadecimal SHA-256 followed by `.zip`. The key is a bare file
/// name and never carries a separator, so a stored descriptor cannot address
/// a path outside the configured archive root.
pub fn is_valid_archive_storage_key(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 68
        && bytes.ends_with(b".zip")
        && bytes[..64]
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
}

/// Where a managed plugin's package content comes from.
///
/// Mirrors the Skills artifact-source contract so the admin surfaces stay
/// consistent: a Drive archive, an existing Drive directory, a Git
/// repository path, or a ZIP archive uploaded through the Backend API and
/// stored by this service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum PluginArtifactSource {
    #[serde(rename = "drive_file")]
    DriveFile {
        #[serde(rename = "driveUri")]
        drive_uri: String,
        #[serde(rename = "checksumSha256")]
        checksum_sha256: String,
        #[serde(
            default,
            rename = "sizeBytes",
            with = "sdkwork_utils_rust::serde_uint64::option"
        )]
        size_bytes: Option<u64>,
    },
    #[serde(rename = "drive_directory")]
    DriveDirectory {
        #[serde(rename = "driveUri")]
        drive_uri: String,
    },
    #[serde(rename = "git")]
    Git {
        #[serde(rename = "repositoryUrl")]
        repository_url: String,
        #[serde(rename = "repositoryPath")]
        repository_path: String,
        #[serde(default, rename = "gitRef")]
        git_ref: Option<String>,
    },
    /// A ZIP archive uploaded through the Plugins Backend API and stored by
    /// this service via `pluginsAdmin.uploadArchive`. `storageKey` is the
    /// safe local file name of the stored archive.
    #[serde(rename = "upload")]
    Upload {
        #[serde(rename = "storageKey")]
        storage_key: String,
        #[serde(rename = "checksumSha256")]
        checksum_sha256: String,
        #[serde(rename = "sizeBytes", with = "sdkwork_utils_rust::serde_uint64")]
        size_bytes: u64,
    },
}

/// Catalog metadata imported from an external plugin registry.
///
/// The artifact `source` above describes content owned by SDKWork. This
/// projection describes a curated discovery entry and keeps the registry's
/// install target separate from uploaded artifacts. `catalogUrl` is the
/// stable identity submitted to a registry-authoritative installer. The
/// `install` string is display-only and must never be treated as an install
/// target by a client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginMarketplaceMetadata {
    pub provider: String,
    pub catalog_url: String,
    #[serde(default)]
    pub page_url: Option<String>,
    #[serde(default)]
    pub owner: Option<String>,
    #[serde(default)]
    pub npm_package: Option<String>,
    #[serde(default)]
    pub tarball_url: Option<String>,
    #[serde(default)]
    pub repository_url: Option<String>,
    #[serde(default)]
    pub repository_path: Option<String>,
    #[serde(default)]
    pub repository_ref: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub install: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub added: Option<String>,
    /// Star count captured by the registry. Stored snapshots keep the
    /// registry's JSON number, so intake accepts either representation while
    /// the wire form stays the contract decimal string (`catalog_numbers`).
    #[serde(default, with = "crate::catalog_numbers")]
    pub stars: Option<u64>,
    #[serde(default)]
    pub stars_checked_at: Option<String>,
    /// Download count captured by the registry, read through the same
    /// number-or-string intake as `stars`.
    #[serde(default, with = "crate::catalog_numbers")]
    pub downloads: Option<u64>,
    #[serde(default)]
    pub downloads_start: Option<String>,
    #[serde(default)]
    pub downloads_end: Option<String>,
    #[serde(default)]
    pub downloads_checked_at: Option<String>,
    /// Release-asset download count from the registry, same intake rule.
    #[serde(default, with = "crate::catalog_numbers")]
    pub github_release_downloads: Option<u64>,
    #[serde(default)]
    pub release_manifest: Option<serde_json::Value>,
    /// Latest release projected from the registry changelog.
    #[serde(default)]
    pub release: Option<PluginMarketplaceRelease>,
    /// Recent repository commits, newest first.
    #[serde(default)]
    pub recent_commits: Vec<PluginMarketplaceCommit>,
    /// Date the registry changelog was checked (`YYYY-MM-DD`).
    #[serde(default)]
    pub updates_checked_at: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub screenshots: Vec<String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub capability_red_lines: Vec<String>,
    #[serde(default)]
    pub capability_checked_at: Option<String>,
    #[serde(default)]
    pub deprecated: bool,
    #[serde(default)]
    pub replacement: Option<String>,
    #[serde(default)]
    pub previous_npm: Vec<String>,
    #[serde(default)]
    pub catalog_revision: Option<String>,
    /// Original registry entry retained for forward-compatible re-projection.
    #[serde(default)]
    pub raw: serde_json::Value,
}

/// Latest release facts retained from the dsh-market changelog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginMarketplaceRelease {
    pub tag: Option<String>,
    pub name: Option<String>,
    pub published_at: Option<String>,
    pub url: Option<String>,
    pub body: Option<String>,
}

/// One recent repository commit retained from the dsh-market changelog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginMarketplaceCommit {
    pub sha: String,
    pub message: Option<String>,
    pub date: Option<String>,
}

/// One stored install target of a catalog plugin.
///
/// `kind` selects the installer namespace (`registry`, `archive`, `git`,
/// `path`, `drive`) and `spec` is the complete specification for it, so a
/// client never has to rebuild the target from display copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInstallTarget {
    pub kind: String,
    pub spec: String,
    #[serde(default)]
    pub package_name: Option<String>,
    #[serde(default)]
    pub package_version: Option<String>,
    #[serde(default)]
    pub is_default: bool,
}

/// One media asset attached to a catalog plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginMedia {
    /// `icon`, `screenshot`, `featured`, or `cover`.
    pub kind: String,
    pub url: String,
    /// Display order inside the media kind.
    pub sort_order: i32,
}

/// Marketplace category grouping managed plugins.
///
/// `id` is a snowflake id serialized as a decimal string on the wire
/// (`API_SPEC.md` section 13.6 int64-string contract).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginCategoryRecord {
    #[serde(with = "sdkwork_utils_rust::serde_int64")]
    pub id: i64,
    pub uuid: String,
    #[serde(default, with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    pub category_code: String,
    pub name: String,
    pub description: Option<String>,
    /// Locale-specific display names keyed by BCP-47 locale.
    #[serde(default = "empty_json_object")]
    pub name_locales: serde_json::Value,
    /// Locale-specific descriptions keyed by BCP-47 locale.
    #[serde(default = "empty_json_object")]
    pub description_locales: serde_json::Value,
    /// Parent category id; `0` is the top-level sentinel.
    #[serde(default, with = "sdkwork_utils_rust::serde_int64")]
    pub parent_id: i64,
    pub sort_order: i32,
    /// Drive image reference used as the category logo.
    #[serde(default)]
    pub icon_ref: Option<String>,
    /// Free-form taxonomy tags used for filtering and display.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Free-form category attributes keyed by operator-defined names.
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
    pub lifecycle_status: PluginLifecycleStatus,
    #[serde(with = "sdkwork_utils_rust::serde_int64")]
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// A managed AI capability plugin.
///
/// The wire field `status` is the serialized entity lifecycle
/// (`lifecycle_status`); install state is tracked separately through
/// `installStatus`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginRecord {
    #[serde(with = "sdkwork_utils_rust::serde_int64")]
    pub id: i64,
    pub uuid: String,
    /// Organization scope of the record. `0` is the tenant-level sentinel a
    /// caller without an organization scope resolves to, so an
    /// `organization`-visible plugin filed at `0` matches those callers only.
    #[serde(default, with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    /// Owner of a `private` plugin. `private` rows are catalog-visible only to
    /// this user id, in addition to the tenant boundary.
    #[serde(default, with = "sdkwork_utils_rust::serde_uint64")]
    pub owner_user_id: u64,
    pub plugin_key: String,
    pub name: String,
    pub description: Option<String>,
    /// Locale-specific display names keyed by BCP-47 locale.
    #[serde(default = "empty_json_object")]
    pub name_locales: serde_json::Value,
    /// Locale-specific descriptions keyed by BCP-47 locale.
    #[serde(default = "empty_json_object")]
    pub description_locales: serde_json::Value,
    /// Plugin icon resolved through the SDKWork media surface.
    #[serde(default)]
    pub icon_url: Option<String>,
    /// Catalog usage count used for popularity ranking and display.
    #[serde(default, with = "sdkwork_utils_rust::serde_uint64")]
    pub usage_count: u64,
    /// Whether this plugin is eligible for featured placement.
    #[serde(default)]
    pub featured: bool,
    /// Lower values appear first among featured plugins.
    #[serde(default)]
    pub featured_order: i32,
    /// Locale-specific featured card title keyed by BCP-47 locale.
    #[serde(default = "empty_json_object")]
    pub featured_title_locales: serde_json::Value,
    /// Locale-specific featured card description keyed by BCP-47 locale.
    #[serde(default = "empty_json_object")]
    pub featured_description_locales: serde_json::Value,
    /// Featured card artwork resolved through the SDKWork media surface.
    #[serde(default)]
    pub featured_image_url: Option<String>,
    #[serde(with = "sdkwork_utils_rust::serde_int64::option")]
    pub category_id: Option<i64>,
    pub category_code: Option<String>,
    pub version_label: String,
    pub provider: Option<String>,
    pub implementation_type: PluginImplementationType,
    pub visibility: PluginVisibility,
    /// Plugin manifest as a JSON object.
    pub manifest: serde_json::Value,
    /// Package content source. `None` keeps legacy manifest-only plugins valid.
    pub source: Option<PluginArtifactSource>,
    /// Optional curated registry projection. This is catalog metadata, not
    /// proof that the current user has installed the plugin.
    #[serde(default)]
    pub marketplace_metadata: Option<PluginMarketplaceMetadata>,
    /// Provider that authored the catalog entry: `sdkwork` for SDKWork-owned
    /// rows, `dsh-market` for curated registry imports.
    #[serde(default = "default_catalog_provider")]
    pub catalog_provider: String,
    /// Registry-authoritative identity of a catalog entry.
    #[serde(default)]
    pub catalog_url: Option<String>,
    /// Human-readable registry page for the entry, when the registry has one.
    #[serde(default)]
    pub catalog_page_url: Option<String>,
    /// Registry owner login (for example a GitHub account).
    #[serde(default)]
    pub owner_login: Option<String>,
    /// npm package name when the entry is installable from a registry.
    #[serde(default)]
    pub npm_package: Option<String>,
    /// Release archive URL of the entry.
    #[serde(default)]
    pub tarball_url: Option<String>,
    /// Source repository of the entry.
    #[serde(default)]
    pub repository_url: Option<String>,
    /// Sub-directory inside the source repository.
    #[serde(default)]
    pub repository_path: Option<String>,
    /// Branch or tag the entry was imported at.
    #[serde(default)]
    pub repository_ref: Option<String>,
    /// Version published in the package registry, when the entry has one.
    #[serde(default)]
    pub registry_version: Option<String>,
    /// Registry first-publication date (`YYYY-MM-DD`).
    #[serde(default)]
    pub added_on: Option<String>,
    /// Star count captured by the catalog importer.
    #[serde(default, with = "sdkwork_utils_rust::serde_uint64")]
    pub stars_count: u64,
    /// When `stars_count` was captured.
    #[serde(default)]
    pub stars_checked_at: Option<String>,
    /// Download count captured by the catalog importer.
    #[serde(default, with = "sdkwork_utils_rust::serde_uint64")]
    pub downloads_count: u64,
    /// First day of the download-count window (`YYYY-MM-DD`).
    #[serde(default)]
    pub downloads_start: Option<String>,
    /// Last day of the download-count window (`YYYY-MM-DD`).
    #[serde(default)]
    pub downloads_end: Option<String>,
    /// When `downloads_count` was captured.
    #[serde(default)]
    pub downloads_checked_at: Option<String>,
    /// Whether the registry marks the entry as deprecated.
    #[serde(default)]
    pub is_deprecated: bool,
    /// Successor entry named by a deprecated registry record.
    #[serde(default)]
    pub replaced_by_catalog_url: Option<String>,
    /// Catalog snapshot revision the entry was imported from.
    #[serde(default)]
    pub catalog_revision: Option<String>,
    /// The stored default install target, when the catalog provides one.
    #[serde(default)]
    pub install_target: Option<PluginInstallTarget>,
    /// Every stored install target, ordered by source priority.
    #[serde(default)]
    pub install_targets: Vec<PluginInstallTarget>,
    /// Media assets, ordered by kind then display order.
    #[serde(default)]
    pub media: Vec<PluginMedia>,
    /// Declared capability codes, in disclosure order.
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// Declared red-line disclosures, in disclosure order.
    #[serde(default)]
    pub capability_red_lines: Vec<String>,
    pub install_status: PluginInstallStatus,
    pub tags: Vec<String>,
    /// IAM role codes allowed to see and use this plugin. An empty list means
    /// every role, which is the default.
    pub allowed_role_codes: Vec<String>,
    #[serde(rename = "status")]
    pub lifecycle_status: PluginLifecycleStatus,
    #[serde(with = "sdkwork_utils_rust::serde_int64")]
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
}

impl PluginRecord {
    pub fn is_enabled(&self) -> bool {
        self.lifecycle_status == PluginLifecycleStatus::Active
    }
}

/// Confirmed Host mutation to persist for one user and device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInstallationSyncCommand {
    pub plugin_key: String,
    pub action: PluginInstallationAction,
    /// Package identity reported by the Host, when it exposes one.
    #[serde(default)]
    pub package_name: Option<String>,
    /// Installed version reported by the Host, when known.
    #[serde(default)]
    pub version: Option<String>,
    /// Exact specification accepted by the Host.
    #[serde(default)]
    pub install_spec: Option<String>,
}

/// Mutation represented by a confirmed Host result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginInstallationAction {
    Installed,
    Updated,
    Removed,
}

/// Persisted installation fact and the catalog snapshot used at synchronization.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInstallationRecord {
    #[serde(with = "sdkwork_utils_rust::serde_int64")]
    pub id: i64,
    pub host_id: String,
    pub plugin_key: String,
    pub package_name: Option<String>,
    pub version: Option<String>,
    pub install_spec: Option<String>,
    pub status: PluginInstallationStatus,
    pub catalog_revision: Option<String>,
    pub snapshot: PluginRecord,
    pub synchronized_at: String,
    pub removed_at: Option<String>,
}

/// Stored state of one user's plugin on one Host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginInstallationStatus {
    Installed,
    Removed,
}

impl PluginInstallationStatus {
    /// Database spelling used by the installation table.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Installed => "installed",
            Self::Removed => "removed",
        }
    }
}

/// Canonical role-assignment list: trimmed, empty entries dropped,
/// de-duplicated and sorted.
pub fn normalize_allowed_role_codes(values: &[String]) -> Vec<String> {
    let mut codes = values
        .iter()
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>();
    codes.sort();
    codes.dedup();
    codes
}

/// One tenant's role-restriction switch for the plugin catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisibilityPolicyRecord {
    pub role_restriction_enabled: bool,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    /// RFC 3339 timestamp; empty when the tenant never configured the catalog.
    pub updated_at: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub updated_by: u64,
}

/// Link between one organization-owned source plugin and its derived
/// tenant-global (`organization_id = 0`) public-market clone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicMarketPublicationRecord {
    /// Source plugin id owned by the caller's organization.
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub source_id: u64,
    /// Source plugin key owned by the caller's organization.
    pub source_key: String,
    /// Derived active tenant-global public clone id.
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub public_id: u64,
}

/// Tenant-and-organization-scoped aggregate counts over every admin-visible
/// plugin matching one query's filters. Each 64-bit count crosses the JSON
/// boundary as a decimal string (`API_SPEC.md` section 13.6).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSummary {
    /// Every non-deleted plugin matching the filters.
    #[serde(with = "sdkwork_utils_rust::serde_int64")]
    pub total: i64,
    /// Matching plugins in the `active` lifecycle status.
    #[serde(with = "sdkwork_utils_rust::serde_int64")]
    pub active: i64,
    /// Matching plugins in the `draft` lifecycle status.
    #[serde(with = "sdkwork_utils_rust::serde_int64")]
    pub draft: i64,
    /// Matching plugins flagged as featured.
    #[serde(with = "sdkwork_utils_rust::serde_int64")]
    pub featured: i64,
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::{PluginRecord, PluginSummary};

    fn base_record() -> Value {
        json!({
            "id": "1", "uuid": "plugin.demo", "organizationId": "0", "ownerUserId": "0",
            "pluginKey": "dsh-demo", "name": "Demo", "description": null,
            "nameLocales": {}, "descriptionLocales": {}, "iconUrl": null, "usageCount": "0",
            "featured": false, "featuredOrder": 0, "featuredTitleLocales": {},
            "featuredDescriptionLocales": {}, "featuredImageUrl": null, "categoryId": null,
            "categoryCode": null, "versionLabel": "1.0.0", "provider": "dsh-market",
            "implementationType": "custom", "visibility": "public", "manifest": {},
            "source": null, "marketplaceMetadata": null, "installStatus": "available",
            "tags": [], "allowedRoleCodes": [], "status": "active", "version": "1",
            "createdAt": "2026-01-01T00:00:00Z", "updatedAt": "2026-01-01T00:00:00Z"
        })
    }

    #[test]
    fn plugin_summary_serializes_every_count_as_a_decimal_string() {
        let summary = PluginSummary {
            total: 9_007_199_254_740_993,
            active: 5,
            draft: 3,
            featured: 2,
        };
        let wire = serde_json::to_value(summary).expect("encode the plugin summary");
        assert_eq!(
            wire,
            json!({
                "total": "9007199254740993",
                "active": "5",
                "draft": "3",
                "featured": "2"
            })
        );
    }

    #[test]
    fn catalog_fields_default_when_a_record_predates_the_catalog_columns() {
        let record: PluginRecord =
            serde_json::from_value(base_record()).expect("decode a legacy plugin record");
        assert_eq!(record.catalog_provider, "sdkwork");
        assert_eq!(record.stars_count, 0);
        assert_eq!(record.downloads_count, 0);
        assert!(!record.is_deprecated);
        assert!(record.install_target.is_none());
        assert!(record.install_targets.is_empty());
        assert!(record.media.is_empty());

        let wire = serde_json::to_value(&record).expect("encode the plugin record");
        assert_eq!(wire["catalogProvider"], json!("sdkwork"));
        assert_eq!(wire["starsCount"], json!("0"));
        assert_eq!(wire["downloadsCount"], json!("0"));
        assert_eq!(wire["isDeprecated"], json!(false));
        assert_eq!(wire["installTarget"], Value::Null);
        assert_eq!(wire["installTargets"], json!([]));
        assert_eq!(wire["media"], json!([]));
        assert_eq!(wire["capabilities"], json!([]));
        assert_eq!(wire["capabilityRedLines"], json!([]));
    }

    #[test]
    fn catalog_facts_and_ranked_targets_round_trip_in_camel_case() {
        let mut value = base_record();
        value["catalogProvider"] = json!("dsh-market");
        value["catalogUrl"] = json!("https://github.com/example/dsh-pet");
        value["ownerLogin"] = json!("example");
        value["starsCount"] = json!("73");
        value["downloadsCount"] = json!("117679");
        value["addedOn"] = json!("2026-10-27");
        value["isDeprecated"] = json!(true);
        value["installTargets"] = json!([
            {
                "kind": "registry",
                "spec": "@example/dsh-pet@0.4.21",
                "packageName": "@example/dsh-pet",
                "packageVersion": "0.4.21",
                "isDefault": true
            },
            {
                "kind": "git",
                "spec": "git+https://github.com/example/dsh-pet.git",
                "packageName": null,
                "packageVersion": null,
                "isDefault": false
            }
        ]);
        value["installTarget"] = value["installTargets"][0].clone();
        value["media"] = json!([
            {"kind": "screenshot", "url": "https://example.invalid/shot.png", "sortOrder": 2}
        ]);
        value["capabilities"] = json!(["network", "fs-read"]);
        value["capabilityRedLines"] = json!(["reads credentials and calls the network"]);

        let record: PluginRecord =
            serde_json::from_value(value).expect("decode a complete catalog record");
        assert_eq!(record.catalog_provider, "dsh-market");
        assert_eq!(record.stars_count, 73);
        assert_eq!(record.downloads_count, 117_679);
        assert_eq!(record.added_on.as_deref(), Some("2026-10-27"));
        assert!(record.is_deprecated);
        assert_eq!(record.install_targets.len(), 2);
        assert!(record.install_targets[0].is_default);
        assert_eq!(record.install_targets[1].kind, "git");
        assert_eq!(
            record
                .install_target
                .as_ref()
                .map(|target| target.kind.as_str()),
            Some("registry")
        );
        assert_eq!(record.media[0].sort_order, 2);
        assert_eq!(record.capabilities, vec!["network", "fs-read"]);
        assert_eq!(record.capability_red_lines.len(), 1);

        let wire = serde_json::to_value(&record).expect("encode the catalog record");
        assert_eq!(
            wire["starsCount"],
            json!("73"),
            "int64 facts stay decimal strings"
        );
        assert_eq!(wire["downloadsCount"], json!("117679"));
        assert_eq!(wire["installTarget"]["kind"], json!("registry"));
        assert_eq!(wire["installTargets"][1]["packageVersion"], Value::Null);
        assert_eq!(wire["media"][0]["sortOrder"], json!(2));
        assert_eq!(
            wire["capabilityRedLines"][0],
            json!("reads credentials and calls the network")
        );
    }

    /// The curated catalog snapshot is stored verbatim from the upstream
    /// registry, where star and download counts are JSON numbers. Reading that
    /// projection with the strict wire helper discarded the metadata and failed
    /// every marketplace page with `50001`; the record must decode it and still
    /// emit the contract decimal string on the wire.
    #[test]
    fn stored_registry_metadata_numbers_decode_into_the_wire_string_form() {
        let mut value = base_record();
        value["marketplaceMetadata"] = json!({
            "provider": "dsh-market",
            "catalogUrl": "https://github.com/00080000/dsh-project-memory",
            "owner": "00080000",
            "version": "0.7.1",
            "categories": ["memory"],
            "added": "2026-08-20",
            "stars": 34,
            "downloads": 9990,
            "githubReleaseDownloads": 0,
            "capabilityRedLines": [],
            "raw": {}
        });

        let record: PluginRecord =
            serde_json::from_value(value).expect("decode a registry snapshot stored with numbers");
        let metadata = record
            .marketplace_metadata
            .as_ref()
            .expect("stored registry projection");
        assert_eq!(metadata.stars, Some(34));
        assert_eq!(metadata.downloads, Some(9_990));
        assert_eq!(metadata.github_release_downloads, Some(0));

        let wire = serde_json::to_value(&record).expect("encode the catalog record");
        assert_eq!(wire["marketplaceMetadata"]["stars"], json!("34"));
        assert_eq!(wire["marketplaceMetadata"]["downloads"], json!("9990"));
        assert_eq!(
            wire["marketplaceMetadata"]["githubReleaseDownloads"],
            json!("0")
        );
    }
}
