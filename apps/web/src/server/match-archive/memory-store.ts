import { isAfter, type ArchivedMatch, type ArchiveQuery, type MatchArchiveStore } from "./store";

/** Keeps matches in process memory: for tests, and for development without a database. */
export class MemoryMatchArchiveStore implements MatchArchiveStore {
  readonly matches = new Map<string, ArchivedMatch>();

  async insert(match: ArchivedMatch): Promise<boolean> {
    const key = `${match.matchId}/${match.stateHash}`;
    if (this.matches.has(key)) return false;
    this.matches.set(key, match);
    return true;
  }

  async list({ modelFingerprint, after, limit }: ArchiveQuery): Promise<ArchivedMatch[]> {
    return [...this.matches.values()]
      .filter((match) => (modelFingerprint === undefined || match.modelFingerprint === modelFingerprint) && (!after || isAfter(match, after)))
      .sort((a, b) => (isAfter(a, b) ? 1 : -1))
      .slice(0, limit);
  }
}
