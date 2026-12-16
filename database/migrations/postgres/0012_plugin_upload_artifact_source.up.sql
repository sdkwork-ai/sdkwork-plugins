-- sdkwork:migration
-- id: 0012_plugin_upload_artifact_source
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Open ai_plugin.source_json to the `upload` descriptor so a ZIP
--   uploaded through the Plugins Backend API (`pluginsAdmin.uploadArchive`)
--   becomes the plugin's stored package source, mirroring the Skills upload
--   source. The integrity constraint pins the descriptor shape at the
--   database boundary: storage key is "<sha256>.zip", checksum agrees, and
--   the size sits inside the service's 10 MiB archive bound.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE ai_plugin DROP CONSTRAINT IF EXISTS ck_ai_plugin_source_kind;
ALTER TABLE ai_plugin ADD CONSTRAINT ck_ai_plugin_source_kind
    CHECK (source_json IS NULL OR source_json ->> 'kind' IN ('drive_file', 'drive_directory', 'git', 'upload'));

ALTER TABLE ai_plugin DROP CONSTRAINT IF EXISTS ck_ai_plugin_source_integrity;
ALTER TABLE ai_plugin ADD CONSTRAINT ck_ai_plugin_source_integrity CHECK (
    source_json IS NULL
    OR CASE source_json ->> 'kind'
        WHEN 'upload' THEN
            source_json ->> 'storageKey' ~ '^[0-9a-f]{64}\.zip$'
            AND source_json ->> 'storageKey' = (source_json ->> 'checksumSha256') || '.zip'
            AND source_json ->> 'checksumSha256' ~ '^[0-9a-f]{64}$'
            AND (source_json ->> 'sizeBytes') ~ '^[0-9]+$'
            AND (source_json ->> 'sizeBytes')::bigint BETWEEN 1 AND 10485760
        WHEN 'drive_file' THEN
            source_json ->> 'checksumSha256' ~ '^[0-9a-f]{64}$'
            AND (
                (source_json ->> 'sizeBytes') IS NULL
                OR (source_json ->> 'sizeBytes') ~ '^[0-9]+$'
            )
        ELSE TRUE
    END
);

COMMIT;
