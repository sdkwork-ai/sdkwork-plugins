export interface UploadedPluginArchive {
  /** Bare file name of the stored archive: its lowercase SHA-256 followed by .zip. Use it as the upload artifact source storageKey. */
  storageKey: string;
  checksumSha256: string;
  sizeBytes: string;
  fileName: string;
  /** Detected plugin.json or manifest.json path inside the ZIP (at the root or inside its single top-level directory), when present. */
  manifestFilePath: string | null;
  /** Manifest name string, when declared. */
  name: string | null;
  /** Manifest description string, when declared. */
  description: string | null;
  /** Manifest version string, when declared. */
  version: string | null;
}
