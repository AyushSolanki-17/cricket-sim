/**
 * One archived match: the gzipped `SavedMatch` plus the columns needed to
 * select matches for analysis without decompressing them.
 */
export type ArchivedMatch = {
  matchId: string;
  stateHash: string;
  receivedAt: string;
  apiVersion: number;
  engineVersion: string;
  modelFingerprint: string;
  appBuild: string;
  wasmHash: string;
  /** Team short names, in config order (index 0 and 1 of `result`). */
  teams: [string, string];
  /** `won:<team index>` or `tie`. */
  result: string;
  /** Legal balls bowled across both innings. */
  legalBalls: number;
  /** Gzipped JSON of the `SavedMatch`, identical for every store. */
  saveGzip: Uint8Array;
};

/**
 * Where archived matches live. The archive's rules never depend on a database:
 * each database gets an adapter that implements this interface.
 */
export interface MatchArchiveStore {
  /** Stores the match. Returns `false` if this match id and final state hash are already stored. */
  insert(match: ArchivedMatch): Promise<boolean>;
}
