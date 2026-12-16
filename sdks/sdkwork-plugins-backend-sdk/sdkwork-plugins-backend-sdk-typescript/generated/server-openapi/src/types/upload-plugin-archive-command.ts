export interface UploadPluginArchiveCommand {
  /** Original archive file name, echoed back in the stored-archive descriptor for operator confirmation. */
  fileName: string;
  /** Base64 of the ZIP archive bytes. The decoded archive is capped at 10 MiB; a larger payload or an undecodable value is rejected with the 40003 problem code. No plugin row is created by this operation. */
  archive: string;
}
