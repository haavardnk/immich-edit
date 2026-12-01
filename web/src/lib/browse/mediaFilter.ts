import { filterNoun, type MediaNoun } from '#lib/browse/mediaNoun.ts';
import type { BrowseFilters } from '#lib/stores/browseControls.svelte.ts';
import type { MediaFilter } from '#lib/types/search.ts';

type MediaFilters = Pick<BrowseFilters, 'visibility' | 'media'>;

export function shownMedia(filters: MediaFilters): MediaFilter {
  return filters.visibility === 'hidden' ? 'photos' : filters.media;
}

export function shownNoun(filters: MediaFilters): MediaNoun {
  return filterNoun(shownMedia(filters));
}
