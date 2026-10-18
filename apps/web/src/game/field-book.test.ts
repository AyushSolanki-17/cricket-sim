import { describe, expect, it } from "vitest";
import type { FieldSetting } from "@cricket-sim/engine";
import { emptyFieldBook, recordField, savedFields } from "./field-book";

const field = (name: string): FieldSetting => ({ name, keeper_up: false, fielders: [] });

describe("field book", () => {
  it("restores a bowler's field for the same batter and end first", () => {
    let book = recordField(emptyFieldBook, { bowler: 1, striker: 10, end: "A" }, field("to 10 from A"));
    book = recordField(book, { bowler: 1, striker: 11, end: "A" }, field("to 11 from A"));
    book = recordField(book, { bowler: 1, striker: 10, end: "B" }, field("to 10 from B"));
    book = recordField(book, { bowler: 2, striker: 10, end: "A" }, field("other bowler"));
    // Strike rotates back to batter 10 at end A: their own field comes back.
    expect(savedFields(book, { bowler: 1, striker: 10, end: "A" }).map((f) => f.name)).toEqual([
      "to 10 from A",
      "to 10 from B",
      "to 11 from A",
    ]);
  });

  it("falls back to the bowler's latest field for a new batter, and to nothing for a new bowler", () => {
    let book = recordField(emptyFieldBook, { bowler: 1, striker: 10, end: "A" }, field("first"));
    book = recordField(book, { bowler: 1, striker: 11, end: "B" }, field("latest"));
    expect(savedFields(book, { bowler: 1, striker: 12, end: "B" }).map((f) => f.name)).toEqual(["latest", "first"]);
    expect(savedFields(book, { bowler: 1, striker: 12, end: "A" }).map((f) => f.name)).toEqual(["first", "latest"]);
    expect(savedFields(book, { bowler: 3, striker: 10, end: "A" })).toEqual([]);
  });

  it("replaces a field saved for the same bowler, batter and end", () => {
    let book = recordField(emptyFieldBook, { bowler: 1, striker: 10, end: "A" }, field("old"));
    book = recordField(book, { bowler: 1, striker: 10, end: "A" }, field("new"));
    expect(book.entries).toHaveLength(1);
    expect(savedFields(book, { bowler: 1, striker: 10, end: "A" }).map((f) => f.name)).toEqual(["new"]);
  });
});
