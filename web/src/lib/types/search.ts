import type { AssetSummary } from './album';
import type { LabelColor } from '#lib/stores/labels.ts';

export type SortDir = 'asc' | 'desc';
export type SortField = 'taken' | 'added' | 'rating' | 'size';
export type Visibility = 'timeline' | 'archive' | 'hidden';
export type MediaKind = 'photos' | 'videos';
export type MediaFilter = 'all' | MediaKind;

export type SearchScope = { album: string } | { person: string } | { tag: string };
export type RatingMatch = { eq: number } | { gte: number } | { lte: number } | 'unrated';
export type IdSet = { all?: string[]; any?: string[]; none?: string[] };

export interface LocalSpan {
  from?: string;
  until?: string;
}

export interface BrowseFilter {
  scope?: SearchScope;
  favorite?: boolean;
  notInAlbum?: boolean;
  untagged?: boolean;
  noPeople?: boolean;
  albums?: IdSet;
  people?: IdSet;
  tags?: IdSet;
  visibility?: Visibility;
  media?: MediaKind;
  rating?: RatingMatch;
  filename?: string;
  filenameExcludes?: string;
  description?: string;
  path?: string;
  pathExcludes?: string;
  ocr?: string;
  minSize?: number;
  maxSize?: number;
  takenAfter?: string;
  takenBefore?: string;
  takenLocal?: LocalSpan;
  addedAfter?: string;
  addedBefore?: string;
  rejected?: 'hide' | 'only';
  label?: LabelColor | 'none';
  make?: (string | null)[];
  model?: (string | null)[];
  lensModel?: (string | null)[];
  country?: (string | null)[];
  state?: (string | null)[];
  city?: (string | null)[];
}

export type SuggestionField = 'make' | 'model' | 'lensModel' | 'country' | 'state' | 'city';

export interface SuggestionQuery {
  field: SuggestionField;
  make?: string[];
  model?: string[];
  country?: string[];
  state?: string[];
}

export interface SearchSort {
  field: SortField;
  direction: SortDir;
}

export interface PageQuery {
  filter: BrowseFilter;
  sort?: SearchSort;
  size: number;
  cursor?: string;
  withExif?: boolean;
}

export interface SmartQuery {
  text: string;
  filter: BrowseFilter;
  size: number;
  cursor?: string;
  withExif?: boolean;
  language?: string;
}

export interface SearchPage {
  items: AssetSummary[];
  nextCursor: string | null;
}

export interface WindowReach {
  before: number;
  after: number;
}

export interface SearchWindow {
  items: AssetSummary[];
  hasBefore: boolean;
  hasAfter: boolean;
}

export interface MonthCount {
  month: string;
  count: number;
}
