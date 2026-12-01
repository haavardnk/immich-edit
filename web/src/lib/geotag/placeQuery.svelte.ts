import { searchPlaces, type Place } from '#lib/api/map.ts';
import type { SavedPlace } from '#lib/api/places.ts';
import { parseCoordinates } from '#lib/geotag/coordinates.ts';
import { placeSections, type PlaceSuggestion } from '#lib/geotag/placeSuggestions.ts';
import { places } from '#lib/stores/places.svelte.ts';
import { errorMessage } from '#lib/utils/errors.ts';

const DEBOUNCE_MS = 300;

export class PlaceQuery {
  query = $state('');
  results = $state.raw<Place[]>([]);
  status = $state('');
  picked = $state(false);
  readonly sections = $derived(
    placeSections({
      query: this.query,
      direct: parseCoordinates(this.query),
      saved: places.saved,
      recent: places.freshRecent,
      found: this.results
    })
  );
  readonly first = $derived(this.sections.flatMap((section) => section.items)[0] ?? null);
  readonly typed = $derived(this.query.trim() !== '');
  readonly #photon: () => boolean;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #pending: AbortController | null = null;

  constructor(photon: () => boolean) {
    this.#photon = photon;
  }

  search = (text: string): void => {
    this.query = text;
    this.picked = false;
    this.#cancel();
    const trimmed = text.trim();
    if (trimmed.length < 2 || !this.#photon() || parseCoordinates(trimmed)) {
      this.results = [];
      this.status = '';
      return;
    }
    this.#timer = setTimeout(() => {
      const controller = new AbortController();
      this.#pending = controller;
      searchPlaces(trimmed, controller.signal)
        .then((found) => {
          if (controller.signal.aborted) return;
          this.results = found;
          this.status = found.length === 0 ? 'No places found' : '';
        })
        .catch((error: unknown) => {
          if (controller.signal.aborted) return;
          this.results = [];
          this.status = errorMessage(error);
        });
    }, DEBOUNCE_MS);
  };

  pick = (suggestion: PlaceSuggestion): void => {
    this.#cancel();
    this.results = [];
    this.status = '';
    this.picked = true;
    this.query = suggestion.place.name;
  };

  clear = (): void => {
    this.#cancel();
    this.query = '';
    this.results = [];
    this.status = '';
    this.picked = false;
  };

  savedOf = (suggestion: PlaceSuggestion): SavedPlace | null => {
    if (!suggestion.saved) return null;
    return places.saved.find((place) => `saved:${place.id}` === suggestion.key) ?? null;
  };

  dispose = (): void => {
    this.#cancel();
  };

  #cancel(): void {
    clearTimeout(this.#timer);
    this.#pending?.abort();
    this.#pending = null;
  }
}
