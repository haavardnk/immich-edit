import { untrack } from 'svelte';
import { browseControls, type BrowseFilters } from '#lib/stores/browseControls.svelte.ts';
import { labelOf } from '#lib/stores/labels.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import type { AssetType } from '#lib/types/asset.ts';
import type { BrowseFilter, MediaKind } from '#lib/types/search.ts';
import { foldText, textMatches } from '#lib/utils/textMatch.ts';
import { holdsWallClock } from './dateBounds';
import { wallClock } from './dayGroups';
import { EXIF_FILTERS } from './exifFilters';
import { ratingHides } from './rating';
import { isRejected } from './reject';
import { sortAssets, timeOf, type SortKey } from './sortAssets';

export const LOADED_FILTERS: (keyof BrowseFilters)[] = [
  'favoriteOnly',
  'media',
  'rating',
  'filename',
  'filenameExcludes',
  'pathExcludes',
  'minSize',
  'maxSize',
  'takenAfter',
  'takenBefore',
  'addedAfter',
  'addedBefore',
  'rejected',
  'label',
  'make',
  'model',
  'lensModel',
  'country',
  'state',
  'city'
];

const MEDIA_TYPES: Record<MediaKind, AssetType> = { photos: 'IMAGE', videos: 'VIDEO' };

function within(value: number | null | undefined, min?: number, max?: number): boolean {
  if (min === undefined && max === undefined) return true;
  if (value == null) return false;
  return (min === undefined || value >= min) && (max === undefined || value <= max);
}

function excludedBy(text: string | undefined, part: string | undefined): boolean {
  return Boolean(text && part && foldText(part.trim()) && textMatches(text, part));
}

export function keepsLoaded(filter: BrowseFilter, asset: AssetSummary): boolean {
  if (filter.media && asset.type !== MEDIA_TYPES[filter.media]) return false;
  if (filter.favorite && !asset.isFavorite) return false;
  if (!textMatches(asset.originalFileName, filter.filename ?? '')) return false;
  if (excludedBy(asset.originalFileName, filter.filenameExcludes)) return false;
  if (excludedBy(asset.originalPath, filter.pathExcludes)) return false;
  if (filter.takenLocal && !holdsWallClock(filter.takenLocal, wallClock(asset))) return false;
  const addedAfter = filter.addedAfter ? Date.parse(filter.addedAfter) : undefined;
  const addedBefore = filter.addedBefore ? Date.parse(filter.addedBefore) : undefined;
  if (!within(timeOf(asset.createdAt), addedAfter, addedBefore)) return false;
  return within(asset.exifInfo?.fileSizeInByte, filter.minSize, filter.maxSize);
}

export function hides(filters: BrowseFilters, asset: AssetSummary): boolean {
  if (ratingHides(filters.rating, asset.exifInfo?.rating)) return true;
  if (filters.rejected !== 'any' && isRejected(asset) !== (filters.rejected === 'only'))
    return true;
  const exif = asset.exifInfo;
  if (
    EXIF_FILTERS.some((key) => filters[key].length > 0 && !filters[key].includes(exif?.[key] ?? ''))
  )
    return true;
  if (filters.label === 'any') return false;
  return labelOf(asset) !== (filters.label === 'none' ? null : filters.label);
}

export function arrangeLoaded(assets: AssetSummary[], key: SortKey): AssetSummary[] {
  const filter = browseControls.filter({});
  const direction = browseControls.sortDir;
  const members = [...assets];
  return untrack(() =>
    sortAssets(
      members.filter((asset) => keepsLoaded(filter, asset)),
      key,
      direction
    )
  );
}
