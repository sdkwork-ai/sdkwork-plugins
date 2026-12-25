export interface PublicMarketPublicationRecord {
  /** Source plugin id owned by the caller's organization. */
  sourceId: string;
  /** Source plugin key owned by the caller's organization. */
  sourceKey: string;
  /** Derived active tenant-global public clone id. */
  publicId: string;
}
