import { formatBytes } from "../format";

export function BulkSelectionSummary({ count, fileBytes }: { count: number; fileBytes: number | null }) {
  return (
    <b className="bulk-selection-summary" aria-live="polite" aria-atomic="true">
      {count} selected{fileBytes !== null && (" · File size: " + formatBytes(fileBytes))}
    </b>
  );
}
