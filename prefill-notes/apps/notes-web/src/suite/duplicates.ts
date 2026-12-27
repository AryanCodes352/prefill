export type DuplicateScan<T> = { groups: T[][]; failed: number };

// Compare candidate files by size and an exact SHA-256 of their local bytes.
export async function scanDuplicateFiles<T>(
  files: T[],
  size: (file: T) => number,
  read: (file: T) => Promise<Uint8Array>,
  digest: (bytes: Uint8Array) => Promise<ArrayBuffer> = (bytes) => crypto.subtle.digest("SHA-256", bytes as unknown as BufferSource),
): Promise<DuplicateScan<T>> {
  const bySize = new Map<number, T[]>();
  for (const f of files) {
    const b = size(f);
    if (b > 0) bySize.set(b, [...(bySize.get(b) ?? []), f]);
  }
  const groups: T[][] = [];
  let failed = 0;
  for (const same of bySize.values()) {
    if (same.length < 2) continue;
    const hashed = await Promise.all(
      same.map(async (f) => {
        try {
          const b = await read(f);
          const hashBuffer = await digest(b);
          return { f, h: [...new Uint8Array(hashBuffer)].map((x) => x.toString(16).padStart(2, "0")).join("") };
        } catch {
          return null;
        }
      }),
    );
    const byHash = new Map<string, T[]>();
    for (const x of hashed) {
      if (x) byHash.set(x.h, [...(byHash.get(x.h) ?? []), x.f]);
      else failed++;
    }
    for (const g of byHash.values()) if (g.length > 1) groups.push(g);
  }
  return { groups, failed };
}

// Ignore a result once the view, catalog or requested retry has changed.
export function startDuplicateScan<T>(scan: () => Promise<DuplicateScan<T>>, onResult: (result: DuplicateScan<T>) => void) {
  let live = true;
  void scan().then((result) => {
    if (live) onResult(result);
  });
  return () => {
    live = false;
  };
}
