import assert from "node:assert/strict";
import { test } from "node:test";
import { selectedFileBytes } from "./bulk-selection.ts";
import { formatBytes } from "../format.ts";

test("sums the selected file bytes before formatting, and updates on deselection", () => {
  assert.equal(formatBytes(selectedFileBytes([1024, 1024])!), "2 KB");
  assert.equal(formatBytes(selectedFileBytes([1024])!), "1 KB");
  assert.equal(formatBytes(selectedFileBytes([512, 512])!), "1 KB");
});

test("no downloadable files or any unknown size hides the total", () => {
  assert.equal(selectedFileBytes([]), null);
  assert.equal(selectedFileBytes([1024, undefined]), null);
  assert.equal(selectedFileBytes([undefined]), null);
});

test("a known empty file is a valid zero-byte selection", () => {
  assert.equal(selectedFileBytes([0]), 0);
  assert.equal(selectedFileBytes([0, 1024]), 1024);
  assert.equal(formatBytes(selectedFileBytes([0])!), "0 B");
});

test("invalid or unrepresentable metadata cannot produce a misleading total", () => {
  for (const size of [NaN, Infinity, -1, 0.5, Number.MAX_SAFE_INTEGER + 1]) {
    assert.equal(selectedFileBytes([1024, size]), null);
  }
  assert.equal(selectedFileBytes([Number.MAX_SAFE_INTEGER, 1]), null);
});
