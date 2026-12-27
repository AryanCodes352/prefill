import assert from "node:assert/strict";
import test from "node:test";
import { countWords, formatWordCount } from "./word-count.ts";

test("countWords handles empty, whitespace-only, single, and multi-line text", () => {
  assert.equal(countWords(""), 0);
  assert.equal(countWords("   \n\t  "), 0);
  assert.equal(countWords("hello"), 1);
  assert.equal(countWords("  one   two\nthree\tfour  "), 4);
});

test("formatWordCount shows selected of total when text is selected and full count when cleared", () => {
  assert.equal(formatWordCount(0, 0), "0 words");
  assert.equal(formatWordCount(1, 0), "1 word");
  assert.equal(formatWordCount(240, 0), "240 words");
  assert.equal(formatWordCount(240, 12), "12 of 240 words");
  assert.equal(formatWordCount(1, 1), "1 of 1 word");
});
