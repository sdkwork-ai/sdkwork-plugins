-- sdkwork:migration
-- id: 0012_plugin_upload_artifact_source.down
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Revert the upload artifact source kind. Plugins whose source is
--   an uploaded archive are removed first because the narrowed constraint
--   would reject their source_json, and their stored archive files are then
--   unreachable.
-- reversible: false
-- rollback: manual
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

DELETE FROM ai_plugin WHERE source_json ->> 'kind' = 'upload';

ALTER TABLE ai_plugin DROP CONSTRAINT IF EXISTS ck_ai_plugin_source_integrity;

ALTER TABLE ai_plugin DROP CONSTRAINT IF EXISTS ck_ai_plugin_source_kind;
ALTER TABLE ai_plugin ADD CONSTRAINT ck_ai_plugin_source_kind
    CHECK (source_json IS NULL OR source_json ->> 'kind' IN ('drive_file', 'drive_directory', 'git'));

COMMIT;
