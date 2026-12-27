/** Byte total of downloadable files, from local metadata only. Unknown is not zero. */
export function selectedFileBytes(sizes: readonly (number | undefined)[]): number | null {
  if (!sizes.length) return null;
  let total = 0;
  for (const size of sizes) {
    if (typeof size !== "number" || !Number.isSafeInteger(size) || size < 0) return null;
    total += size;
    if (!Number.isSafeInteger(total)) return null;
  }
  return total;
}
