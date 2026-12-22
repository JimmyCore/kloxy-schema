/** Match the inspector to the same set as the command signature, independent of pick order. */
export function selectionKey(ids: Iterable<number>): string {
  return Array.from(ids).sort((a, b) => a - b).join(",");
}

export function selectionPatch(ids: readonly number[] | Set<number>, page: number) {
  const count = ids instanceof Set ? ids.size : ids.length;
  return {
    selection: count,
    selectionPage: page,
    selectionKey: count ? selectionKey(ids) : "",
  };
}

export function selectionMatches(detail: { page: number; sel: number[] } | null, page: number, key: string): boolean {
  return !!key && detail?.page === page && selectionKey(detail.sel) === key;
}
