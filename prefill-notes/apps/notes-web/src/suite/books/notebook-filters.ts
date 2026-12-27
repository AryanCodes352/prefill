import { tags, type Mark } from "./model.ts";

export type NotebookFilterState = {
  file: string;
  tag: string;
  page: string;
  q: string;
  kind: string;
  color: string;
  reviewOnly: boolean;
  top: number;
};

export type FilterableNotebookRow = {
  m: Mark;
  name: string;
  bookKey: string;
};

export function hasActiveNotebookFilters(
  state: Pick<NotebookFilterState, "file" | "tag" | "page" | "kind" | "color" | "reviewOnly">,
  inReader: boolean,
): boolean {
  return Boolean(
    (!inReader && state.file) || state.tag || state.page || state.kind || state.color || state.reviewOnly,
  );
}

export function resetNotebookFilters(state: NotebookFilterState): NotebookFilterState {
  return {
    ...state,
    file: "",
    tag: "",
    page: "",
    kind: "",
    color: "",
    reviewOnly: false,
  };
}

export function filterNotebookRows<T extends FilterableNotebookRow>(
  rows: readonly T[],
  state: Pick<NotebookFilterState, "file" | "tag" | "page" | "q" | "kind" | "color" | "reviewOnly">,
): T[] {
  const query = state.q.toLowerCase();
  return rows.filter(
    ({ m, name, bookKey }) =>
      !m.deleted &&
      (!state.file || bookKey === state.file) &&
      (!state.tag || tags(m.tags).includes(state.tag)) &&
      (!state.page || String(m.page + 1) === state.page) &&
      (!state.kind || m.kind === state.kind) &&
      (!state.color || m.color === state.color) &&
      (!state.reviewOnly || Boolean(m.review)) &&
      [name, m.note, m.quote, m.tags, m.page + 1].join(" ").toLowerCase().includes(query),
  );
}
