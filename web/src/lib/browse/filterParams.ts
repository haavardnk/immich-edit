import type { ReadonlyURL, ReadonlyURLSearchParams } from '$app/state';
import {
  FILTER_DEFAULTS,
  isDefaultFilter,
  REJECTED_FILTERS,
  type BrowseFilters,
  type LabelFilter
} from '#lib/stores/browseControls.svelte.ts';
import { immichCapabilities } from '#lib/stores/immichCapabilities.svelte.ts';
import { LABEL_COLORS } from '#lib/stores/labels.ts';
import type { MediaFilter, Visibility } from '#lib/types/search.ts';
import { EXACT_RATINGS, RANGE_RATINGS, type RatingFilter } from './rating';
import { UNKNOWN_EXIF, type ExifFilterKey } from './exifFilters';
import { megabytes } from './fileSize';
import {
  ID_FILTERS,
  ID_MATCHES,
  NO_IDS,
  idFilter,
  type IdFilter,
  type IdFilterKey
} from './idFilters';
import { structuredRoute, supportsFilter } from './browseRoutes';
import { readBound } from './dateBounds';

const VISIBILITIES: Visibility[] = ['timeline', 'archive', 'hidden'];
const MEDIA: MediaFilter[] = ['all', 'photos', 'videos'];
const LABELS: LabelFilter[] = ['any', 'none', ...LABEL_COLORS];

const PARAMS: Record<keyof BrowseFilters, string> = {
  favoriteOnly: 'favorite',
  notInAlbum: 'noalbum',
  untagged: 'untagged',
  noPeople: 'nopeople',
  albums: 'album',
  people: 'person',
  tags: 'tag',
  rating: 'rating',
  filename: 'filename',
  filenameExcludes: 'excludename',
  pathExcludes: 'excludepath',
  minSize: 'minsize',
  maxSize: 'maxsize',
  visibility: 'visibility',
  media: 'media',
  takenAfter: 'after',
  takenBefore: 'before',
  addedAfter: 'addedafter',
  addedBefore: 'addedbefore',
  rejected: 'rejected',
  label: 'label',
  make: 'make',
  model: 'model',
  lensModel: 'lens',
  country: 'country',
  state: 'state',
  city: 'city'
};

const MATCH_PARAMS: Record<IdFilterKey, string> = {
  albums: 'albumsmatch',
  people: 'peoplematch',
  tags: 'tagsmatch'
};

const TYPED_KEYS: (keyof BrowseFilters)[] = [
  'filename',
  'filenameExcludes',
  'pathExcludes',
  'minSize',
  'maxSize',
  'takenAfter',
  'takenBefore',
  'addedAfter',
  'addedBefore'
];

function values(params: ReadonlyURLSearchParams, key: ExifFilterKey): string[] {
  const all = [...new Set(params.getAll(PARAMS[key]))];
  const known = all.filter((value) => value !== UNKNOWN_EXIF);
  const read = known.length > 0 ? known : all;
  return read.length <= 1 || immichCapabilities.structuredSearch ? read : [];
}

function ids(params: ReadonlyURLSearchParams, key: IdFilterKey, structured: boolean): IdFilter {
  const read = [...new Set(params.getAll(PARAMS[key]).filter(Boolean))];
  const match = ID_MATCHES.find((m) => m === params.get(MATCH_PARAMS[key])) ?? 'all';
  return structured || match === 'all' ? idFilter(read, match) : NO_IDS;
}

export function readFilterParams(url: ReadonlyURL): BrowseFilters {
  const params = url.searchParams;
  const get = (key: keyof BrowseFilters): string | null => params.get(PARAMS[key]);
  const structured = structuredRoute(url);
  const ratings: RatingFilter[] = structured ? [...EXACT_RATINGS, ...RANGE_RATINGS] : EXACT_RATINGS;
  const visibility =
    VISIBILITIES.find((v) => v === get('visibility')) ?? FILTER_DEFAULTS.visibility;
  const filters: BrowseFilters = {
    favoriteOnly: get('favoriteOnly') === '1',
    notInAlbum: get('notInAlbum') === '1',
    untagged: get('untagged') === '1',
    noPeople: get('noPeople') === '1',
    albums: ids(params, 'albums', structured),
    people: ids(params, 'people', structured),
    tags: ids(params, 'tags', structured),
    rating: ratings.find((r) => String(r) === get('rating')) ?? FILTER_DEFAULTS.rating,
    filename: get('filename') ?? '',
    filenameExcludes: get('filenameExcludes') ?? '',
    pathExcludes: get('pathExcludes') ?? '',
    minSize: megabytes(get('minSize')),
    maxSize: megabytes(get('maxSize')),
    visibility,
    media:
      visibility === 'hidden'
        ? FILTER_DEFAULTS.media
        : (MEDIA.find((m) => m === get('media')) ?? FILTER_DEFAULTS.media),
    takenAfter: readBound(get('takenAfter')),
    takenBefore: readBound(get('takenBefore')),
    addedAfter: readBound(get('addedAfter')),
    addedBefore: readBound(get('addedBefore')),
    rejected: REJECTED_FILTERS.find((r) => r === get('rejected')) ?? FILTER_DEFAULTS.rejected,
    label: LABELS.find((l) => l === get('label')) ?? FILTER_DEFAULTS.label,
    make: values(params, 'make'),
    model: values(params, 'model'),
    lensModel: values(params, 'lensModel'),
    country: values(params, 'country'),
    state: values(params, 'state'),
    city: values(params, 'city')
  };
  const unsupported = (Object.keys(filters) as (keyof BrowseFilters)[])
    .filter((key) => !supportsFilter(url, key))
    .map((key) => [key, FILTER_DEFAULTS[key]]);
  return { ...filters, ...Object.fromEntries(unsupported) };
}

export function withFilterParams(url: ReadonlyURL, filters: BrowseFilters): URL {
  const next = new URL(url.href);
  for (const name of [...Object.values(PARAMS), ...Object.values(MATCH_PARAMS)]) {
    next.searchParams.delete(name);
  }
  for (const key of Object.keys(PARAMS) as (keyof BrowseFilters)[]) {
    if (isDefaultFilter(filters, key)) continue;
    const value = filters[key];
    const written = Array.isArray(value)
      ? value
      : typeof value === 'object' && value !== null
        ? value.ids
        : [value === true ? '1' : String(value)];
    for (const item of written) next.searchParams.append(PARAMS[key], item);
  }
  for (const key of ID_FILTERS) {
    const { ids, match } = filters[key];
    if (ids.length > 0 && match !== 'all') next.searchParams.set(MATCH_PARAMS[key], match);
  }
  return next;
}

export function isTypedEdit(from: BrowseFilters, to: BrowseFilters): boolean {
  const changed = (Object.keys(to) as (keyof BrowseFilters)[]).filter(
    (key) => JSON.stringify(from[key]) !== JSON.stringify(to[key])
  );
  return (
    changed.length > 0 && changed.every((key) => TYPED_KEYS.includes(key) && from[key] && to[key])
  );
}
