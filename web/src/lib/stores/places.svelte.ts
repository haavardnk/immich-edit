import {
  clearRecentPlaces,
  createPlace,
  deletePlace,
  listPlaces,
  markPlaceUsed,
  rememberPlace,
  updatePlace,
  type RecentPlace,
  type SavedPlace,
  type SavedPlaceInput
} from '#lib/api/places.ts';
import type { GeoLocation } from '#lib/browse/locationOps.ts';
import { DEFAULT_RADIUS_METRES, radiusText } from '#lib/geotag/placeRadius.ts';
import { sameSpot, spotOf } from '#lib/geotag/spots.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';

function byUse(a: SavedPlace, b: SavedPlace): number {
  return (
    b.used_at.localeCompare(a.used_at) ||
    a.name.localeCompare(b.name, undefined, { sensitivity: 'base' })
  );
}

export function placeInput(
  place: SavedPlace,
  name: string = place.name,
  radius: number = place.radius_m
): SavedPlaceInput {
  return {
    name,
    radius_m: radius,
    lat: place.lat,
    lon: place.lon,
    city: place.city,
    state: place.state,
    country: place.country
  };
}

export class PlacesStore {
  saved = $state.raw<SavedPlace[]>([]);
  recent = $state.raw<RecentPlace[]>([]);
  loaded = $state(false);
  #loading: Promise<void> | null = null;
  #resizes: Promise<unknown> = Promise.resolve();

  readonly freshRecent = $derived(
    this.recent.filter((spot) => !this.saved.some((place) => sameSpot(place, spot)))
  );
  readonly summary = $derived(
    this.freshRecent.length > 0
      ? `${this.saved.length} saved · ${this.freshRecent.length} recent`
      : `${this.saved.length} saved`
  );

  ensure = (): Promise<void> => {
    this.#loading ??= this.#load();
    return this.#loading;
  };

  #load = async (): Promise<void> => {
    try {
      const places = await listPlaces();
      this.saved = [...places.saved].sort(byUse);
      this.recent = places.recent;
      this.loaded = true;
    } catch (e) {
      this.#loading = null;
      toasts.fail('Could not load saved places', e);
    }
  };

  #put(place: SavedPlace): void {
    this.saved = [...this.saved.filter((p) => p.id !== place.id), place].sort(byUse);
  }

  savedAt = (location: Pick<GeoLocation, 'lat' | 'lon'>): SavedPlace | null =>
    this.saved.find((place) => sameSpot(place, location)) ?? null;

  create = async (
    name: string,
    location: GeoLocation,
    radius: number = DEFAULT_RADIUS_METRES
  ): Promise<SavedPlace | null> => {
    await this.ensure();
    try {
      const place = await createPlace({ name, radius_m: radius, ...spotOf(location) });
      this.#put(place);
      toasts.push('success', `Saved ${place.name}`);
      return place;
    } catch (e) {
      toasts.fail('Could not save the place', e);
      return null;
    }
  };

  update = async (place: SavedPlace, input: SavedPlaceInput): Promise<boolean> => {
    await this.ensure();
    try {
      this.#put(await updatePlace(place.id, input));
      return true;
    } catch (e) {
      toasts.fail('Could not update the place', e);
      return false;
    }
  };

  rename = (place: SavedPlace, name: string): Promise<boolean> =>
    this.update(place, placeInput(place, name));

  move = async (place: SavedPlace, location: GeoLocation): Promise<boolean> => {
    const moved = await this.update(place, {
      name: place.name,
      radius_m: place.radius_m,
      ...spotOf(location)
    });
    if (moved) {
      toasts.push('success', `Moved ${place.name}`, {
        action: { label: 'Undo', run: () => void this.#putBack(place) }
      });
    }
    return moved;
  };

  resize = (place: SavedPlace, radius: number): Promise<boolean> => {
    const run = this.#resizes.then(() => this.#resize(place.id, radius));
    this.#resizes = run;
    return run;
  };

  #resize = async (id: string, radius: number): Promise<boolean> => {
    const place = this.saved.find((p) => p.id === id);
    if (!place) return false;
    if (radius === place.radius_m) return true;
    const resized = await this.update(place, placeInput(place, place.name, radius));
    if (resized) {
      toasts.push('success', `Resized ${place.name} to ${radiusText(radius)}`, {
        action: { label: 'Undo', run: () => void this.#putBack(place) }
      });
    }
    return resized;
  };

  #putBack = async (place: SavedPlace): Promise<void> => {
    const current = this.saved.find((p) => p.id === place.id);
    if (current) await this.update(current, placeInput(place));
  };

  remove = async (place: SavedPlace): Promise<void> => {
    await this.ensure();
    this.saved = this.saved.filter((p) => p.id !== place.id);
    try {
      await deletePlace(place.id);
      toasts.push('success', `Removed ${place.name}`, {
        action: { label: 'Undo', run: () => void this.#restore(place) }
      });
    } catch (e) {
      this.#put(place);
      toasts.fail('Could not remove the place', e);
    }
  };

  #restore = async (place: SavedPlace): Promise<void> => {
    try {
      this.#put(await createPlace(placeInput(place)));
    } catch (e) {
      toasts.fail('Could not restore the place', e);
    }
  };

  noteUse = (location: GeoLocation): void => {
    const place = this.savedAt(location);
    if (place) {
      this.#put({ ...place, used_at: new Date().toISOString() });
      markPlaceUsed(place.id).catch(() => undefined);
      return;
    }
    rememberPlace(spotOf(location))
      .then((recent) => {
        this.recent = recent;
      })
      .catch(() => undefined);
  };

  clearRecent = async (): Promise<void> => {
    const before = this.recent;
    this.recent = [];
    try {
      await clearRecentPlaces();
    } catch (e) {
      this.recent = before;
      toasts.fail('Could not clear recent places', e);
    }
  };
}

export const places = new PlacesStore();
