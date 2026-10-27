import type { ArchivedMatch, MatchArchiveStore } from "./store";

/** Keeps matches in process memory: for tests, and for development without a database. */
export class MemoryMatchArchiveStore implements MatchArchiveStore {
  readonly matches = new Map<string, ArchivedMatch>();

  async insert(match: ArchivedMatch): Promise<boolean> {
    const key = `${match.matchId}/${match.stateHash}`;
    if (this.matches.has(key)) return false;
    this.matches.set(key, match);
    return true;
  }
}
