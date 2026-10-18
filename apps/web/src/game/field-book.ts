import type { End, FieldSetting } from "@cricket-sim/engine";

/** A field the captain set, remembered for this bowler, batter and end. */
export type FieldEntry = {
  bowler: number;
  striker: number;
  end: End;
  field: FieldSetting;
  /** Increases with every save, so the latest field wins within a tier. */
  seq: number;
};

export type FieldBook = { entries: FieldEntry[]; seq: number };

export const emptyFieldBook: FieldBook = { entries: [], seq: 0 };

export type FieldKey = { bowler: number; striker: number; end: End };

/** Save a field, replacing the one for the same bowler, batter and end. */
export function recordField(book: FieldBook, key: FieldKey, field: FieldSetting): FieldBook {
  const seq = book.seq + 1;
  const entries = book.entries.filter(
    (entry) => !(entry.bowler === key.bowler && entry.striker === key.striker && entry.end === key.end),
  );
  return { entries: [...entries, { ...key, field, seq }], seq };
}

/**
 * Saved fields to try for a ball, best first: this bowler to this batter from
 * this end, then from either end, then this bowler from this end to anyone,
 * then this bowler's latest field. Placements are batter-relative, so a field
 * set for one batter mirrors correctly for a left-hander.
 */
export function savedFields(book: FieldBook, key: FieldKey): FieldSetting[] {
  const tiers: Array<(entry: FieldEntry) => boolean> = [
    (entry) => entry.striker === key.striker && entry.end === key.end,
    (entry) => entry.striker === key.striker,
    (entry) => entry.end === key.end,
    () => true,
  ];
  const mine = book.entries.filter((entry) => entry.bowler === key.bowler);
  const seen = new Set<number>();
  const fields: FieldSetting[] = [];
  for (const tier of tiers) {
    const match = mine.filter((entry) => tier(entry) && !seen.has(entry.seq)).sort((a, b) => b.seq - a.seq)[0];
    if (!match) continue;
    seen.add(match.seq);
    fields.push(match.field);
  }
  return fields;
}
