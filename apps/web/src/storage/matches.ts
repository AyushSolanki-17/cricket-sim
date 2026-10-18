import type { SavedMatch } from "@cricket-sim/engine";
import { emptyFieldBook, type FieldBook } from "@/game/field-book";

const STORAGE_KEY = "cricket-sim.active-match.v1";

export type StoredMatch = { id: string; saved: SavedMatch; savedAt: string };

export function readStoredMatch(): StoredMatch | null {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return null;
    const value = JSON.parse(raw) as StoredMatch;
    if (!value.id || !value.saved?.config || !Array.isArray(value.saved.commands)) return null;
    return value;
  } catch {
    return null;
  }
}

export function writeStoredMatch(value: StoredMatch): void {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(value));
  } catch {
    // Storage can be disabled or full; the in-memory match remains playable.
  }
}

export function clearStoredMatch(): void {
  try {
    localStorage.removeItem(STORAGE_KEY);
  } catch {
    // Ignore unavailable local storage.
  }
}

const FIELD_BOOK_KEY = "cricket-sim.field-book.v1";

/** The captain's saved fields for a match; another match's book reads as empty. */
export function readFieldBook(matchId: string): FieldBook {
  try {
    const raw = localStorage.getItem(FIELD_BOOK_KEY);
    if (!raw) return emptyFieldBook;
    const value = JSON.parse(raw) as { matchId?: string; book?: FieldBook };
    if (value.matchId !== matchId || !Array.isArray(value.book?.entries)) return emptyFieldBook;
    return value.book;
  } catch {
    return emptyFieldBook;
  }
}

export function writeFieldBook(matchId: string, book: FieldBook): void {
  try {
    localStorage.setItem(FIELD_BOOK_KEY, JSON.stringify({ matchId, book }));
  } catch {
    // Storage can be disabled or full; the fields stay remembered for this visit.
  }
}
