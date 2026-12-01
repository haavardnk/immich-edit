import { searchMetadata } from '#lib/api/search.ts';
import type { AssetSummary } from '#lib/types/album.ts';

const HOUR = 3_600_000;
const SEARCH_MARGIN = 14 * HOUR;
const PAGE = 500;
const MAX_PAGES = 10;

export function stillsOnly(assets: readonly AssetSummary[]): AssetSummary[] {
  return assets.filter((asset) => asset.type !== 'VIDEO');
}

export interface TimeRange {
  start: number;
  end: number;
}

export function searchRange(start: number, end: number): TimeRange {
  return { start: start - SEARCH_MARGIN, end: end + SEARCH_MARGIN };
}

export function covers(range: TimeRange | null, start: number, end: number): boolean {
  return range !== null && start >= range.start && end <= range.end;
}

export async function photosAround(range: TimeRange): Promise<AssetSummary[]> {
  const filter = {
    takenAfter: new Date(range.start).toISOString(),
    takenBefore: new Date(range.end).toISOString(),
    media: 'photos' as const
  };
  const found: AssetSummary[] = [];
  let cursor: string | undefined;
  for (let page = 0; page < MAX_PAGES; page += 1) {
    const result = await searchMetadata({
      filter,
      sort: { field: 'taken', direction: 'asc' },
      size: PAGE,
      withExif: true,
      ...(cursor ? { cursor } : {})
    });
    found.push(...result.items);
    if (!result.nextCursor) break;
    cursor = result.nextCursor;
  }
  return found;
}
