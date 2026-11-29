import type { BrowsePager } from '#lib/stores/browsing.svelte.ts';

export function stubPager(overrides: Partial<BrowsePager> = {}): BrowsePager {
  return {
    hasMore: false,
    hasPrevious: false,
    loadingMore: false,
    loadMore: async () => false,
    loadPrevious: async () => false,
    loadEdge: async () => false,
    jumpTo: async () => false,
    holds: async (ids) => new Set(ids),
    ...overrides
  };
}
