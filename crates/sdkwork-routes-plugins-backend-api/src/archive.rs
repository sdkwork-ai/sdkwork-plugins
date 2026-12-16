//! Content-addressed storage and inspection of uploaded plugin ZIP archives.
//!
//! The Backend API accepts the archive inside a JSON body as base64 because
//! the surface has no multipart pipeline. Decoding, inspection, and storage
//! mirror the Skills archive contract so both admin forms behave identically:
//! bounded decode, unsafe-entry and decompression-bomb rejection, then an
//! atomic content-addressed write under the archive's SHA-256.
//!
//! Unlike skills there is no mandated entrypoint file: the plugin contract
//! carries an arbitrary manifest object, so inspection only *detects* an
//! optional `plugin.json` / `manifest.json` (at the ZIP root or inside one
//! top-level directory) and reads its `name` / `description` / `version`
//! strings for the admin form's autofill. An archive without a manifest is
//! still a valid upload.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use sdkwork_plugins_contract::{
    is_valid_archive_storage_key, PluginArtifactSource, MAX_UPLOADED_ARCHIVE_BYTES,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::response::ApiProblem;

/// Environment variable naming the local root the archives are stored under.
pub const ARCHIVE_STORAGE_ROOT_ENV: &str = "SDKWORK_PLUGINS_ARCHIVE_ROOT";
/// Default archive root, relative to the service working directory.
pub const DEFAULT_ARCHIVE_STORAGE_ROOT: &str = "var/plugin-uploads";

/// A ZIP this service will store, counted before decompression.
const MAX_ARCHIVE_ENTRIES: usize = 512;
/// Upper bound of the sum of all declared uncompressed entry sizes.
const MAX_EXTRACTED_BYTES: u64 = 64 * 1024 * 1024;
/// Upper bound of one detected manifest document.
const MAX_MANIFEST_BYTES: u64 = 256 * 1024;
/// Manifest file names recognized at the archive root or in one top folder.
const MANIFEST_FILE_NAMES: [&str; 2] = ["plugin.json", "manifest.json"];

/// Local, content-addressed archive storage. A repeated upload of the same
/// bytes keeps one stored file, so storing an archive before its plugin
/// exists is idempotent and abandoning the surrounding form leaves at most
/// one orphaned object.
#[derive(Clone, Debug)]
pub struct PluginArchiveStore {
    root: PathBuf,
}

impl PluginArchiveStore {
    /// Uses `SDKWORK_PLUGINS_ARCHIVE_ROOT`, falling back to
    /// `var/plugin-uploads` under the service working directory.
    pub fn from_env() -> Self {
        let root = std::env::var(ARCHIVE_STORAGE_ROOT_ENV)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_ARCHIVE_STORAGE_ROOT));
        Self { root }
    }

    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &std::path::Path {
        &self.root
    }

    /// Stores `bytes` under their SHA-256 and returns the bare storage key.
    /// The write is atomic (temporary sibling + rename into place).
    pub fn write(&self, bytes: &[u8], checksum_sha256: &str) -> Result<String, PluginArchiveError> {
        let storage_key = format!("{checksum_sha256}.zip");
        std::fs::create_dir_all(&self.root).map_err(PluginArchiveError::StorageWrite)?;
        let target = self.root.join(&storage_key);
        if target.is_file() {
            return Ok(storage_key);
        }
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        let temporary = self.root.join(format!(
            ".{checksum_sha256}.{}.{nonce}.tmp",
            std::process::id()
        ));
        std::fs::write(&temporary, bytes).map_err(PluginArchiveError::StorageWrite)?;
        match std::fs::rename(&temporary, &target) {
            Ok(()) => Ok(storage_key),
            Err(error) => {
                let _ = std::fs::remove_file(&temporary);
                if target.is_file() {
                    Ok(storage_key)
                } else {
                    Err(PluginArchiveError::StorageWrite(error))
                }
            }
        }
    }

    /// Byte length of one stored archive without reading it.
    pub fn stored_len(&self, storage_key: &str) -> Result<u64, PluginArchiveError> {
        if !is_valid_archive_storage_key(storage_key) {
            return Err(PluginArchiveError::StoredArchiveMissing);
        }
        match std::fs::metadata(self.root.join(storage_key)) {
            Ok(metadata) => Ok(metadata.len()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Err(PluginArchiveError::StoredArchiveMissing)
            }
            Err(error) => Err(PluginArchiveError::StorageRead(error)),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PluginArchiveError {
    #[error("archive exceeds the {MAX_UPLOADED_ARCHIVE_BYTES} byte limit")]
    ArchiveTooLarge,
    #[error("archive payload is not valid base64")]
    InvalidBase64,
    #[error("archive is not a readable ZIP file")]
    InvalidZip,
    #[error("archive contains more than {MAX_ARCHIVE_ENTRIES} entries")]
    TooManyEntries,
    #[error("archive contains an unsafe entry path")]
    UnsafeEntry,
    #[error("archive expands beyond {MAX_EXTRACTED_BYTES} bytes")]
    ExtractsTooFar,
    #[error("archive is empty")]
    EmptyArchive,
    #[error("plugin archive could not be written to local storage")]
    StorageWrite(#[source] std::io::Error),
    #[error("plugin archive could not be read from local storage")]
    StorageRead(#[source] std::io::Error),
    #[error("stored plugin archive is missing")]
    StoredArchiveMissing,
}

impl From<PluginArchiveError> for ApiProblem {
    fn from(error: PluginArchiveError) -> Self {
        let message = error.to_string();
        match error {
            PluginArchiveError::ArchiveTooLarge | PluginArchiveError::InvalidBase64 => {
                ApiProblem::invalid_parameter(message)
            }
            PluginArchiveError::StorageWrite(_)
            | PluginArchiveError::StorageRead(_)
            | PluginArchiveError::StoredArchiveMissing => {
                ApiProblem::internal_server_error(message)
            }
            _ => ApiProblem::bad_request(message),
        }
    }
}

/// Facts read from one inspected archive: the detected manifest location and
/// its `name` / `description` / `version` strings, when declared.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginArchiveMetadata {
    pub manifest_file_path: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub version: Option<String>,
    pub entry_count: usize,
}

/// One decoded, inspected, and stored archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPluginArchive {
    pub storage_key: String,
    pub checksum_sha256: String,
    pub size_bytes: u64,
    pub metadata: PluginArchiveMetadata,
}

/// Decodes, inspects, and stores one base64 ZIP archive. Runs synchronously;
/// the handler places it on a blocking worker.
pub fn prepare_stored_archive(
    store: &PluginArchiveStore,
    encoded_archive: &str,
) -> Result<StoredPluginArchive, PluginArchiveError> {
    let archive = decode_plugin_archive(encoded_archive)?;
    let metadata = inspect_plugin_archive(&archive)?;
    let checksum_sha256 = sha256_hex(&archive);
    let size_bytes =
        u64::try_from(archive.len()).map_err(|_| PluginArchiveError::ArchiveTooLarge)?;
    let storage_key = store.write(&archive, &checksum_sha256)?;
    Ok(StoredPluginArchive {
        storage_key,
        checksum_sha256,
        size_bytes,
        metadata,
    })
}

/// Rejects an `upload` source whose archive bytes were never stored, mirroring
/// the Skills rule: a typed checksum alone must not reference a phantom
/// archive. Missing/non-upload sources pass untouched.
pub fn ensure_uploaded_archive_stored(
    store: &PluginArchiveStore,
    source: Option<&PluginArtifactSource>,
) -> Result<(), ApiProblem> {
    let Some(PluginArtifactSource::Upload {
        storage_key,
        checksum_sha256: _,
        size_bytes,
    }) = source
    else {
        return Ok(());
    };
    match store.stored_len(storage_key) {
        Ok(stored_bytes) if stored_bytes == *size_bytes => Ok(()),
        Ok(stored_bytes) => Err(ApiProblem::internal_server_error(format!(
            "stored plugin archive {storage_key} is {stored_bytes} bytes but the source records {size_bytes} bytes"
        ))),
        Err(PluginArchiveError::StoredArchiveMissing) => Err(ApiProblem::invalid_parameter(
            "the uploaded plugin archive has not been stored; upload the ZIP archive before creating the plugin",
        )),
        Err(error) => Err(ApiProblem::from(error)),
    }
}

/// Backend-api archive upload command (`pluginsAdmin.uploadArchive`). Tenant,
/// organization, and actor come from the authenticated request context only.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadPluginArchiveCommand {
    pub file_name: String,
    pub archive: String,
}

/// Response payload of `pluginsAdmin.uploadArchive`: the stored archive and
/// the optional manifest facts the admin form uses for autofill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadedPluginArchive {
    pub storage_key: String,
    pub checksum_sha256: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub size_bytes: u64,
    pub file_name: String,
    pub manifest_file_path: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub version: Option<String>,
}

impl From<(&str, StoredPluginArchive)> for UploadedPluginArchive {
    fn from((file_name, stored): (&str, StoredPluginArchive)) -> Self {
        Self {
            storage_key: stored.storage_key,
            checksum_sha256: stored.checksum_sha256,
            size_bytes: stored.size_bytes,
            file_name: file_name.to_string(),
            manifest_file_path: stored.metadata.manifest_file_path,
            name: stored.metadata.name,
            description: stored.metadata.description,
            version: stored.metadata.version,
        }
    }
}

pub fn decode_plugin_archive(encoded: &str) -> Result<Vec<u8>, PluginArchiveError> {
    let compact: String = encoded
        .chars()
        .filter(|character| !character.is_ascii_whitespace())
        .collect();
    let max_encoded = MAX_UPLOADED_ARCHIVE_BYTES
        .checked_add(2)
        .map(|value| value / 3)
        .and_then(|value| value.checked_mul(4))
        .and_then(|value| value.checked_add(4))
        .unwrap_or(u64::MAX);
    let encoded_length = u64::try_from(compact.len()).unwrap_or(u64::MAX);
    if encoded_length > max_encoded {
        return Err(PluginArchiveError::ArchiveTooLarge);
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(compact.as_bytes())
        .map_err(|_| PluginArchiveError::InvalidBase64)?;
    let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    if size == 0 {
        return Err(PluginArchiveError::InvalidBase64);
    }
    if size > MAX_UPLOADED_ARCHIVE_BYTES {
        return Err(PluginArchiveError::ArchiveTooLarge);
    }
    Ok(bytes)
}

pub fn inspect_plugin_archive(bytes: &[u8]) -> Result<PluginArchiveMetadata, PluginArchiveError> {
    let mut archive =
        ZipArchive::new(Cursor::new(bytes)).map_err(|_| PluginArchiveError::InvalidZip)?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(PluginArchiveError::TooManyEntries);
    }
    let entry_count = archive.len();
    if entry_count == 0 {
        return Err(PluginArchiveError::EmptyArchive);
    }

    let mut extracted_bytes: u64 = 0;
    let mut root_manifest: Option<usize> = None;
    // Top-level directory -> entry index of its manifest.
    let mut nested_manifests: BTreeMap<String, usize> = BTreeMap::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|_| PluginArchiveError::InvalidZip)?;
        let components = safe_entry_components(entry.name())?;
        extracted_bytes = extracted_bytes
            .checked_add(entry.size())
            .filter(|total| *total <= MAX_EXTRACTED_BYTES)
            .ok_or(PluginArchiveError::ExtractsTooFar)?;
        if entry.is_dir() {
            continue;
        }
        match components.as_slice() {
            [file] if MANIFEST_FILE_NAMES.contains(&file.as_str()) => {
                root_manifest = Some(index);
            }
            [directory, file] if MANIFEST_FILE_NAMES.contains(&file.as_str()) => {
                nested_manifests.entry(directory.clone()).or_insert(index);
            }
            _ => {}
        }
    }

    // A root manifest wins; otherwise a single top-level folder's manifest is
    // used. Anything else simply carries no detected manifest.
    let detected = match root_manifest {
        Some(index) => (entries_base_name(&mut archive, index), index),
        None if nested_manifests.len() == 1 => {
            let (directory, index) = nested_manifests
                .into_iter()
                .next()
                .expect("single nested manifest entry");
            let file_name = entries_base_name(&mut archive, index);
            (format!("{directory}/{file_name}"), index)
        }
        None => {
            return Ok(PluginArchiveMetadata {
                entry_count,
                ..PluginArchiveMetadata::default()
            });
        }
    };
    let (manifest_file_path, manifest_index) = detected;

    let mut metadata = PluginArchiveMetadata {
        manifest_file_path: Some(manifest_file_path),
        entry_count,
        ..PluginArchiveMetadata::default()
    };
    let entry = archive
        .by_index(manifest_index)
        .map_err(|_| PluginArchiveError::InvalidZip)?;
    if entry.size() <= MAX_MANIFEST_BYTES {
        let mut content = Vec::new();
        let read = entry
            .take(MAX_MANIFEST_BYTES.saturating_add(1))
            .read_to_end(&mut content)
            .is_ok()
            && u64::try_from(content.len()).unwrap_or(u64::MAX) <= MAX_MANIFEST_BYTES;
        if read {
            if let Ok(text) = String::from_utf8(content) {
                apply_manifest_facts(&mut metadata, &text);
            }
        }
    }
    Ok(metadata)
}

fn entries_base_name(archive: &mut ZipArchive<Cursor<&[u8]>>, index: usize) -> String {
    match archive.by_index(index) {
        Ok(entry) => entry
            .name()
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_string(),
        Err(_) => String::new(),
    }
}

/// Reads `name` / `description` / `version` string fields from a manifest
/// JSON document. Unparseable manifests carry no facts and never fail upload.
fn apply_manifest_facts(metadata: &mut PluginArchiveMetadata, text: &str) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    let Some(object) = value.as_object() else {
        return;
    };
    let fact = |key: &str| {
        object
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    metadata.name = fact("name");
    metadata.description = fact("description");
    metadata.version = fact("version");
}

/// Normalizes one ZIP entry path into components, rejecting anything that
/// could address a path outside the archive root.
fn safe_entry_components(raw_name: &str) -> Result<Vec<String>, PluginArchiveError> {
    if raw_name.is_empty()
        || raw_name.contains('\0')
        || raw_name.contains('\\')
        || raw_name.starts_with('/')
        || raw_name.as_bytes().get(1) == Some(&b':')
    {
        return Err(PluginArchiveError::UnsafeEntry);
    }
    if raw_name.chars().any(char::is_control) {
        return Err(PluginArchiveError::UnsafeEntry);
    }
    let mut components = Vec::new();
    for component in raw_name.split('/') {
        if component.is_empty() || component == "." {
            continue;
        }
        if component == ".." {
            return Err(PluginArchiveError::UnsafeEntry);
        }
        components.push(component.to_string());
    }
    Ok(components)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buffer = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut buffer);
            let options = zip::write::SimpleFileOptions::default();
            for (name, content) in entries {
                writer.start_file(*name, options).expect("start zip entry");
                writer.write_all(content).expect("write zip entry");
            }
            writer.finish().expect("finish zip");
        }
        buffer.into_inner()
    }

    fn temp_root(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "sdkwork-plugins-archive-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or_default()
        ))
    }

    #[test]
    fn stores_a_plugin_archive_and_detects_its_unpacked_manifest() {
        let root = temp_root("manifest");
        let store = PluginArchiveStore::new(&root);
        let manifest = br#"{"name":"Demo plugin","description":"Does demos","version":"1.2.3"}"#;
        let archive = zip_bytes(&[
            ("demo/plugin.json", manifest),
            ("demo/index.js", b"export {}"),
        ]);
        let encoded = base64::engine::general_purpose::STANDARD.encode(&archive);

        let stored = prepare_stored_archive(&store, &encoded).expect("archive stored");
        assert_eq!(
            format!("{}.zip", stored.checksum_sha256),
            stored.storage_key
        );
        assert_eq!(
            Some("demo/plugin.json".to_string()),
            stored.metadata.manifest_file_path
        );
        assert_eq!(Some("Demo plugin".to_string()), stored.metadata.name);
        assert_eq!(Some("1.2.3".to_string()), stored.metadata.version);
        assert_eq!(2, stored.metadata.entry_count);

        let source = PluginArtifactSource::Upload {
            storage_key: stored.storage_key.clone(),
            checksum_sha256: stored.checksum_sha256.clone(),
            size_bytes: stored.size_bytes,
        };
        ensure_uploaded_archive_stored(&store, Some(&source)).expect("stored archive accepted");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn accepts_an_archive_without_any_manifest() {
        let archive = zip_bytes(&[("index.js", b"export {}")]);
        let metadata = inspect_plugin_archive(&archive).expect("archive inspected");
        assert_eq!(None, metadata.manifest_file_path);
        assert_eq!(1, metadata.entry_count);
    }

    #[test]
    fn rejects_a_phantom_upload_source_that_was_never_stored() {
        let root = temp_root("phantom");
        let store = PluginArchiveStore::new(&root);
        let checksum = "a".repeat(64);
        let source = PluginArtifactSource::Upload {
            storage_key: format!("{checksum}.zip"),
            checksum_sha256: checksum,
            size_bytes: 1024,
        };
        assert!(ensure_uploaded_archive_stored(&store, Some(&source)).is_err());
        assert!(ensure_uploaded_archive_stored(&store, None).is_ok());
    }

    #[test]
    fn rejects_a_zip_slip_entry() {
        let archive = zip_bytes(&[("../escape.js", b"x"), ("plugin.json", b"{}")]);
        assert!(matches!(
            inspect_plugin_archive(&archive),
            Err(PluginArchiveError::UnsafeEntry)
        ));
    }
}
