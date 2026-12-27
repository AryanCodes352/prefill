import assert from "node:assert/strict";
import test from "node:test";
import {
  filterNotebookRows,
  hasActiveNotebookFilters,
  resetNotebookFilters,
  type NotebookFilterState,
} from "./notebook-filters.ts";
import { buildNotebookExport } from "./notebook-export.ts";
import type { Mark } from "./model.ts";

function makeMark(overrides: Partial<Mark> = {}): Mark {
  return {
    id: "m1",
    kind: "highlight",
    page: 0,
    quote: "Sample passage",
    note: "",
    tags: "",
    color: "#f59e0b",
    created: 1,
    updated: 1,
    ...overrides,
  };
}

test("resetNotebookFilters clears book, tag, location, mark type, and color while keeping search text", () => {
  const active: NotebookFilterState = {
    file: "book-1",
    tag: "#important",
    page: "12",
    q: "quantum",
    kind: "Highlight",
    color: "#f59e0b",
    reviewOnly: true,
    top: 240,
  };

  assert.equal(hasActiveNotebookFilters(active, false), true);
  const reset = resetNotebookFilters(active);
  assert.deepEqual(reset, {
    file: "",
    tag: "",
    page: "",
    q: "quantum",
    kind: "",
    color: "",
    reviewOnly: false,
    top: 240,
  });
  assert.equal(hasActiveNotebookFilters(reset, false), false);
});

test("reader notebook ignores library book filter and stays independent from library scope", () => {
  const store = new Map<string, NotebookFilterState>();
  const libraryState: NotebookFilterState = {
    file: "book-2",
    tag: "#ref",
    page: "3",
    q: "architecture",
    kind: "Note",
    color: "#3b82f6",
    reviewOnly: true,
    top: 0,
  };
  const readerState: NotebookFilterState = {
    file: "",
    tag: "#chapter1",
    page: "5",
    q: "theorem",
    kind: "Highlight",
    color: "#f59e0b",
    reviewOnly: true,
    top: 120,
  };

  store.set("library", libraryState);
  store.set("book-1", readerState);

  assert.equal(hasActiveNotebookFilters(readerState, true), true);
  store.set("book-1", resetNotebookFilters(readerState));

  // Reader filters are cleared while search text remains
  assert.deepEqual(store.get("book-1"), {
    file: "",
    tag: "",
    page: "",
    q: "theorem",
    kind: "",
    color: "",
    reviewOnly: false,
    top: 120,
  });
  assert.equal(hasActiveNotebookFilters(store.get("book-1")!, true), false);

  // Library notebook state is untouched
  assert.deepEqual(store.get("library"), libraryState);
});

test("persisted reset state stays cleared after navigating away and returning", () => {
  const store = new Map<string, NotebookFilterState>();
  const initial: NotebookFilterState = {
    file: "book-1",
    tag: "#todo",
    page: "4",
    q: "summary",
    kind: "Bookmark",
    color: "#10b981",
    reviewOnly: true,
    top: 50,
  };
  store.set("library", initial);
  store.set("library", resetNotebookFilters(store.get("library")!));

  // Simulate remount reading persisted state
  const restored = store.get("library")!;
  assert.equal(restored.q, "summary");
  assert.equal(restored.file, "");
  assert.equal(restored.tag, "");
  assert.equal(restored.page, "");
  assert.equal(restored.kind, "");
  assert.equal(restored.color, "");
  assert.equal(restored.reviewOnly, false);
});

test("reviewOnly filters to active flagged marks only, combines with other filters, and scopes export", () => {
  const normal = {
    m: makeMark({ id: "normal", quote: "Alpha insight", tags: "#study", page: 2, review: false }),
    name: "Book A",
    bookKey: "book-a",
  };
  const flagged = {
    m: makeMark({ id: "flagged", quote: "Alpha check again", tags: "#study", page: 2, review: true }),
    name: "Book A",
    bookKey: "book-a",
  };
  const deletedFlagged = {
    m: makeMark({
      id: "deleted-flagged",
      quote: "Alpha deleted",
      tags: "#study",
      page: 2,
      review: true,
      deleted: 123,
    }),
    name: "Book A",
    bookKey: "book-a",
  };
  const otherBookFlagged = {
    m: makeMark({ id: "other-flagged", quote: "Beta check", tags: "#other", page: 4, review: true }),
    name: "Book B",
    bookKey: "book-b",
  };
  const all = [normal, flagged, deletedFlagged, otherBookFlagged];

  // With reviewOnly on, only active flagged marks appear (never deleted or unflagged)
  const reviewOnlyRows = filterNotebookRows(all, {
    file: "",
    tag: "",
    page: "",
    q: "",
    kind: "",
    color: "",
    reviewOnly: true,
  });
  assert.deepEqual(
    reviewOnlyRows.map((r) => r.m.id),
    ["flagged", "other-flagged"],
  );

  // Combines with query and other filters
  const combined = filterNotebookRows(all, {
    file: "book-a",
    tag: "#study",
    page: "3",
    q: "alpha",
    kind: "highlight",
    color: "#f59e0b",
    reviewOnly: true,
  });
  assert.deepEqual(
    combined.map((r) => r.m.id),
    ["flagged"],
  );

  // Filtered export includes only the active flagged mark
  const exported = buildNotebookExport(combined, [], {
    json: true,
    includeNotes: true,
    origin: "https://prefill.example",
  });
  assert.ok(exported);
  assert.equal(exported.count, 1);
  assert.match(exported.text, /Alpha check again/);
  assert.doesNotMatch(exported.text, /Alpha insight/);
  assert.doesNotMatch(exported.text, /Alpha deleted/);
});
