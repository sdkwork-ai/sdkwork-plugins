/** A ZIP archive uploaded through the Plugins Backend API and stored by this service. The checksum is the SHA-256 of the uploaded archive bytes. */
export interface PluginArtifactUploadSource {
  kind: 'upload';
  /** Bare file name of the stored archive: its lowercase SHA-256 followed by .zip. The key never carries a directory separator. */
  storageKey: string;
  checksumSha256: string;
  sizeBytes: string;
}
