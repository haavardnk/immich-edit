import { reverseGeocode, type PlaceName } from '#lib/api/map.ts';
import type { SavedPlace } from '#lib/api/places.ts';
import type { GeoPoint } from '#lib/browse/info/photoInfo.ts';
import { DEFAULT_RADIUS_METRES } from '#lib/geotag/placeRadius.ts';
import { places } from '#lib/stores/places.svelte.ts';

export type PlaceEdit =
  { kind: 'move'; place: SavedPlace; at: GeoPoint } | { kind: 'create'; at: GeoPoint };

export const PLACE_ZOOM = 14;

export interface PlaceCircleSpec {
  at: GeoPoint;
  metres: number;
}

export interface PlaceMenuAt {
  x: number;
  y: number;
  at: GeoPoint;
  name?: string;
  detail?: string;
}

export interface MapPlacesHost {
  hover: (place: SavedPlace | null) => void;
  show: (place: SavedPlace) => void;
  goTo: (at: GeoPoint) => void;
  create: (at?: GeoPoint, name?: string) => void;
  move: (place: SavedPlace) => void;
  photos: (place: SavedPlace) => void;
}

export class PlaceEditor {
  #cardId = $state<string | null>(null);
  readonly card = $derived(
    this.#cardId ? (places.saved.find((place) => place.id === this.#cardId) ?? null) : null
  );
  #resizeId = $state<string | null>(null);
  readonly resizing = $derived(
    this.#resizeId ? (places.saved.find((place) => place.id === this.#resizeId) ?? null) : null
  );
  edit = $state.raw<PlaceEdit | null>(null);
  dragged = $state.raw<GeoPoint | null>(null);
  draft = $state<number | null>(null);
  menu = $state.raw<PlaceMenuAt | null>(null);
  renaming = $state.raw<SavedPlace | null>(null);
  name = $state('');
  where = $state.raw<PlaceName | null>(null);
  busy = $state(false);
  #lookup = 0;

  get createRadius(): number {
    return this.draft ?? DEFAULT_RADIUS_METRES;
  }

  readonly circle = $derived.by((): PlaceCircleSpec | null => {
    const edit = this.edit;
    if (edit) {
      const metres = edit.kind === 'move' ? edit.place.radius_m : this.createRadius;
      return { at: this.dragged ?? edit.at, metres };
    }
    const place = this.resizing ?? this.card;
    return place ? { at: place, metres: this.draft ?? place.radius_m } : null;
  });

  open = (place: SavedPlace): void => {
    if (this.edit || this.#resizeId) return;
    this.menu = null;
    this.draft = null;
    this.#cardId = place.id;
  };

  close = (): void => {
    this.#cardId = null;
    if (!this.#resizeId) this.draft = null;
  };

  startResize = (place: SavedPlace): void => {
    this.#cardId = null;
    this.menu = null;
    this.draft = place.radius_m;
    this.#resizeId = place.id;
  };

  cancelResize = (): void => {
    this.#resizeId = null;
    this.draft = null;
  };

  finishResize = async (): Promise<void> => {
    const place = this.resizing;
    const radius = this.draft;
    if (!place || radius === null || this.busy) return;
    this.busy = true;
    try {
      if (await places.resize(place, radius)) this.cancelResize();
    } finally {
      this.busy = false;
    }
  };

  startMove = (place: SavedPlace): void => {
    this.#cardId = null;
    this.menu = null;
    this.where = { city: place.city, state: place.state, country: place.country };
    this.dragged = null;
    this.edit = { kind: 'move', place, at: { lat: place.lat, lon: place.lon } };
  };

  startCreate = (at: GeoPoint, name = ''): void => {
    this.#cardId = null;
    this.menu = null;
    this.name = name;
    this.where = null;
    this.dragged = null;
    this.draft = DEFAULT_RADIUS_METRES;
    this.edit = { kind: 'create', at };
    void this.#look(at, name === '');
  };

  place = (at: GeoPoint): void => {
    const edit = this.edit;
    if (!edit) return;
    this.dragged = null;
    this.edit = { ...edit, at };
    void this.#look(at, false);
  };

  cancel = (): void => {
    this.edit = null;
    this.dragged = null;
    this.draft = null;
    this.busy = false;
  };

  done = async (): Promise<void> => {
    const edit = this.edit;
    if (!edit || this.busy) return;
    const name = this.name.trim();
    if (edit.kind === 'create' && !name) return;
    this.busy = true;
    try {
      const named = await reverseGeocode(edit.at.lat, edit.at.lon).catch(() => null);
      const location = { ...edit.at, place: named };
      const saved =
        edit.kind === 'move'
          ? await places.move(edit.place, location)
          : (await places.create(name, location, this.createRadius)) !== null;
      if (saved && this.edit === edit) this.cancel();
    } finally {
      this.busy = false;
    }
  };

  #look = async (at: GeoPoint, fillName: boolean): Promise<void> => {
    const ticket = ++this.#lookup;
    const named = await reverseGeocode(at.lat, at.lon).catch(() => null);
    if (ticket !== this.#lookup) return;
    this.where = named;
    if (fillName && !this.name.trim()) this.name = named?.city ?? '';
  };
}
