import assert from "node:assert/strict";
import { test } from "node:test";
import { scanDuplicateFiles, startDuplicateScan, type DuplicateScan } from "./duplicates.ts";

const files = [
  { id: "a", size: 2, bytes: "ab" },
  { id: "b", size: 2, bytes: "ab" },
  { id: "c", size: 2, bytes: "ab" },
  { id: "d", size: 2, bytes: "cd" },
];
type File = (typeof files)[number];
const size = (file: File) => file.size;
const read = async (file: File) => new TextEncoder().encode(file.bytes);

test("one failed member of a candidate pair makes the scan incomplete", async () => {
  const scan = await scanDuplicateFiles(files.slice(0, 2), size, async (file) => {
    if (file.id === "b") throw Error("offline");
    return read(file);
  });
  assert.deepEqual(scan.groups, []);
  assert.equal(scan.failed, 1);
});

test("verified duplicates remain visible alongside failed files", async () => {
  const scan = await scanDuplicateFiles(files, size, async (file) => {
    if (file.id === "c") throw Error("offline");
    return read(file);
  });
  assert.deepEqual(scan.groups.map((group) => group.map((file) => file.id)), [["a", "b"]]);
  assert.equal(scan.failed, 1);
});

test("a successful retry clears the failure and finds the full group", async () => {
  let fail = true;
  const readWithRetry = async (file: File) => {
    if (fail && file.id === "b") throw Error("offline");
    return read(file);
  };
  const first = await scanDuplicateFiles(files.slice(0, 2), size, readWithRetry);
  assert.equal(first.failed, 1);
  fail = false;
  const second = await scanDuplicateFiles(files.slice(0, 2), size, readWithRetry);
  assert.deepEqual(second.groups.map((group) => group.map((file) => file.id)), [["a", "b"]]);
  assert.equal(second.failed, 0);
});

test("digest failures are recorded without treating unlike bytes as duplicates", async () => {
  let calls = 0;
  const scan = await scanDuplicateFiles(files, size, read, async (data) => {
    if (++calls === 3) throw Error("digest unavailable");
    return crypto.subtle.digest("SHA-256", data as unknown as BufferSource);
  });
  assert.deepEqual(scan.groups.map((group) => group.map((file) => file.id)), [["a", "b"]]);
  assert.equal(scan.failed, 1);
});

test("files with unique sizes do not need to be read", async () => {
  const unique = { id: "e", size: 3, bytes: "abc" };
  const scan = await scanDuplicateFiles([...files.slice(0, 2), unique], size, async (file) => {
    assert.notEqual(file.id, "e");
    return read(file);
  });
  assert.deepEqual(scan.groups.map((group) => group.map((file) => file.id)), [["a", "b"]]);
  assert.equal(scan.failed, 0);
});

test("an obsolete scan cannot replace the result of the new scan", async () => {
  let complete!: (result: DuplicateScan<File>) => void;
  const pending = new Promise<DuplicateScan<File>>((resolve) => { complete = resolve; });
  const results: DuplicateScan<File>[] = [];
  const cancel = startDuplicateScan(() => pending, (result) => results.push(result));
  cancel();
  const fresh = { groups: [files.slice(0, 2)], failed: 0 };
  startDuplicateScan(() => Promise.resolve(fresh), (result) => results.push(result));
  await Promise.resolve();
  complete({ groups: [], failed: 1 });
  await pending;
  assert.deepEqual(results, [fresh]);
});
