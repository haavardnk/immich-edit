import type { SavedPlace } from '#lib/api/places.ts';
import type { GeoPoint } from '#lib/browse/info/photoInfo.ts';
import { PlaceQuery } from '#lib/geotag/placeQuery.svelte.ts';
import type { PlaceSuggestion } from '#lib/geotag/placeSuggestions.ts';
import { fly } from '#lib/map/flight.ts';
import { dropFoundPin } from '#lib/map/foundPin.ts';
import { PLACE_ZOOM, type PlaceMenuAt } from '#lib/map/placeEditor.svelte.ts';
import type { Map as MapLibreMap, Marker } from 'maplibre-gl';

type MapLibre = typeof import('maplibre-gl');

export interface MapSearchHost {
  show: (place: SavedPlace) => void;
  menu: (menu: PlaceMenuAt | null) => void;
}

interface Found {
  at: GeoPoint;
  name: string;
  detail: string;
}

export class MapSearch {
  readonly query: PlaceQuery;
  open = $state(false);
  focused = $state(false);
  quiet = $state(false);
  found = $state.raw<Found | null>(null);
  readonly #host: MapSearchHost;
  #map: MapLibreMap | null = null;
  #lib: MapLibre | null = null;
  #pin: Marker | null = null;
  #flight = 0;

  constructor(photon: () => boolean, host: MapSearchHost) {
    this.query = new PlaceQuery(photon);
    this.#host = host;
  }

  attach = (map: MapLibreMap, lib: MapLibre): (() => void) => {
    this.#map = map;
    this.#lib = lib;
    return () => {
      this.close();
      this.#map = null;
      this.#lib = null;
    };
  };

  get listed(): boolean {
    return this.#active && this.query.first !== null;
  }

  get noted(): string {
    return this.#active ? this.query.status : '';
  }

  get #active(): boolean {
    return this.open && this.focused && !this.quiet && this.query.typed && !this.query.picked;
  }

  type = (text: string): void => {
    this.quiet = false;
    this.query.search(text);
  };

  begin = (): void => {
    this.#forget();
    this.open = true;
  };

  pick = (suggestion: PlaceSuggestion): void => {
    const saved = this.query.savedOf(suggestion);
    this.query.pick(suggestion);
    this.#forget();
    if (saved) {
      this.#host.show(saved);
      this.#land();
      return;
    }
    const { name, detail, lat, lon } = suggestion.place;
    const found = { at: { lat, lon }, name, detail };
    this.found = found;
    this.#fly(found);
  };

  close = (): void => {
    this.#fold();
    this.#forget();
  };

  dispose = (): void => {
    this.close();
    this.query.dispose();
  };

  reopen = (): void => {
    const found = this.found;
    const map = this.#map;
    if (!found || !map) return;
    const point = map.project([found.at.lon, found.at.lat]);
    this.#host.menu({ x: point.x, y: point.y, ...found });
  };

  #fly(found: Found): void {
    const map = this.#map;
    const lib = this.#lib;
    if (!map || !lib) return;
    this.#pin = dropFoundPin(lib, map, found.at, found.name, this.reopen);
    fly(map, found.at, Math.max(map.getZoom(), PLACE_ZOOM));
    this.#land(this.reopen);
  }

  #land(then?: () => void): void {
    const map = this.#map;
    if (!map) return;
    const flight = ++this.#flight;
    const landed = (): void => {
      if (flight !== this.#flight) return;
      this.#fold();
      then?.();
    };
    if (map.isMoving()) map.once('moveend', landed);
    else landed();
  }

  #fold(): void {
    this.query.clear();
    this.open = false;
    this.quiet = false;
    this.focused = false;
  }

  #forget(): void {
    ++this.#flight;
    if (this.found) this.#host.menu(null);
    this.found = null;
    this.#unpin();
  }

  #unpin(): void {
    this.#pin?.remove();
    this.#pin = null;
  }
}
