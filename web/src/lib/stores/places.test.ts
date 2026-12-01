import type { SavedPlace } from '#lib/api/places.ts';
import { PlacesStore } from '#lib/stores/places.svelte.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  listPlaces: vi.fn(() => Promise.resolve({ saved: [], recent: [] })),
  updatePlace: vi.fn((id: string, input: object) => Promise.resolve({ id, ...input })),
  markPlaceUsed: vi.fn(() => Promise.resolve()),
  rememberPlace: vi.fn((spot: { lat: number }) =>
    Promise.resolve([{ id: 'r1', used_at: 'now', ...spot }])
  )
}));

vi.mock('#lib/api/places.ts', () => ({
  listPlaces: h.listPlaces,
  updatePlace: h.updatePlace,
  markPlaceUsed: h.markPlaceUsed,
  rememberPlace: h.rememberPlace
}));

const HYTTA: SavedPlace = {
  id: 'hytta',
  name: 'Hytta',
  radius_m: 100,
  lat: 60.6289,
  lon: 6.4153,
  city: 'Voss',
  state: null,
  country: null,
  created_at: '2026-11-01T00:00:00Z',
  used_at: '2026-11-01T00:00:00Z'
};

beforeEach(() => {
  h.markPlaceUsed.mockClear();
  h.rememberPlace.mockClear();
});

describe('places store', () => {
  it('marks a saved place used when photos land on it', () => {
    const store = new PlacesStore();
    store.saved = [HYTTA];
    store.noteUse({ lat: 60.62891, lon: 6.41531, place: null });
    expect(h.markPlaceUsed).toHaveBeenCalledWith('hytta');
    expect(h.rememberPlace).not.toHaveBeenCalled();
    expect(store.saved[0]?.used_at).not.toBe(HYTTA.used_at);
  });

  it('remembers any other spot and hides recents that sit on a saved place', async () => {
    const store = new PlacesStore();
    store.saved = [HYTTA];
    store.noteUse({ lat: 59.9, lon: 10.7, place: { city: 'Oslo', state: null, country: null } });
    expect(h.rememberPlace).toHaveBeenCalledWith({
      lat: 59.9,
      lon: 10.7,
      city: 'Oslo',
      state: null,
      country: null
    });
    await vi.waitFor(() => expect(store.recent).toHaveLength(1));
    store.recent = [...store.recent, { ...HYTTA, id: 'r2', used_at: 'then' }];
    expect(store.freshRecent.map((spot) => spot.id)).toEqual(['r1']);
  });

  it('resizes a place and keeps its radius when it moves', async () => {
    const store = new PlacesStore();
    await store.ensure();
    store.saved = [HYTTA];
    expect(await store.resize(HYTTA, 250)).toBe(true);
    expect(h.updatePlace).toHaveBeenLastCalledWith(
      'hytta',
      expect.objectContaining({ name: 'Hytta', radius_m: 250, lat: HYTTA.lat })
    );
    const resized = store.saved[0];
    if (!resized) throw new Error('missing place');
    await store.move(resized, { lat: 60.7, lon: 6.5, place: null });
    expect(h.updatePlace).toHaveBeenLastCalledWith(
      'hytta',
      expect.objectContaining({ radius_m: 250, lat: 60.7 })
    );
  });

  it('runs back-to-back resizes in order so Undo restores the previous radius', async () => {
    const store = new PlacesStore();
    await store.ensure();
    store.saved = [HYTTA];
    const first = store.resize(HYTTA, 150);
    const second = store.resize(HYTTA, 1500);
    expect(await Promise.all([first, second])).toEqual([true, true]);
    expect(store.saved[0]?.radius_m).toBe(1500);
    const undo = toasts.items.find((toast) => toast.message === 'Resized Hytta to 1.5 km');
    undo?.action?.run();
    await vi.waitFor(() => expect(store.saved[0]?.radius_m).toBe(150));
  });
});
