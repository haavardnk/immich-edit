import type { Place } from '#lib/api/map.ts';
import type { SavedPlace } from '#lib/api/places.ts';
import { places } from '#lib/stores/places.svelte.ts';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PlaceQuery } from './placeQuery.svelte.ts';

const mocks = vi.hoisted(() => ({
  searchPlaces: vi.fn<(query: string, signal?: AbortSignal) => Promise<Place[]>>()
}));

vi.mock('#lib/api/map.ts', () => ({ searchPlaces: mocks.searchPlaces }));

const voss: Place = { name: 'Voss', detail: 'Vestland, Norway', lat: 60.6, lon: 6.4 };

function savedPlace(id: string, name: string): SavedPlace {
  return {
    id,
    name,
    lat: 60.39,
    lon: 5.32,
    city: 'Bergen',
    state: null,
    country: 'Norway',
    radius_m: 100,
    created_at: '2026-11-24T10:00:00Z',
    used_at: '2026-11-24T10:00:00Z'
  };
}

describe('PlaceQuery', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    mocks.searchPlaces.mockReset();
    places.saved = [];
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('waits for typing to pause before asking Photon', async () => {
    mocks.searchPlaces.mockResolvedValue([voss]);
    const query = new PlaceQuery(() => true);
    query.search('Vo');
    query.search('Vos');
    await vi.advanceTimersByTimeAsync(299);
    expect(mocks.searchPlaces).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(mocks.searchPlaces).toHaveBeenCalledTimes(1);
    expect(mocks.searchPlaces.mock.calls[0]?.[0]).toBe('Vos');
    expect(query.results).toEqual([voss]);
    expect(query.first?.place.name).toBe('Voss');
  });

  it('drops an answer that a newer search replaced', async () => {
    let answer: (found: Place[]) => void = () => undefined;
    mocks.searchPlaces.mockImplementationOnce(
      () => new Promise<Place[]>((resolve) => (answer = resolve))
    );
    mocks.searchPlaces.mockResolvedValueOnce([]);
    const query = new PlaceQuery(() => true);
    query.search('Voss');
    await vi.advanceTimersByTimeAsync(300);
    const first = mocks.searchPlaces.mock.calls[0]?.[1];
    query.search('Bergen');
    expect(first?.aborted).toBe(true);
    answer([voss]);
    await vi.advanceTimersByTimeAsync(300);
    expect(query.results).toEqual([]);
    expect(query.status).toBe('No places found');
  });

  it('never sends coordinates, short text or anything without Photon', async () => {
    const query = new PlaceQuery(() => false);
    query.search('Voss');
    const coordinates = new PlaceQuery(() => true);
    coordinates.search('60.39, 5.32');
    coordinates.search('V');
    await vi.advanceTimersByTimeAsync(1000);
    expect(mocks.searchPlaces).not.toHaveBeenCalled();
    coordinates.search('60.39, 5.32');
    expect(coordinates.first?.trail).toBe('Go to');
  });

  it('shows the error when the search fails', async () => {
    mocks.searchPlaces.mockRejectedValue(new Error('Photon is down'));
    const query = new PlaceQuery(() => true);
    query.search('Voss');
    await vi.advanceTimersByTimeAsync(300);
    expect(query.status).toBe('Photon is down');
  });

  it('keeps the picked name and forgets the list, and clear starts over', async () => {
    mocks.searchPlaces.mockResolvedValue([voss]);
    const query = new PlaceQuery(() => true);
    query.search('Vos');
    await vi.advanceTimersByTimeAsync(300);
    const first = query.first;
    expect(first).not.toBeNull();
    if (first) query.pick(first);
    expect(query).toMatchObject({ picked: true, query: 'Voss', results: [] });
    query.clear();
    expect(query).toMatchObject({ picked: false, query: '', status: '', typed: false });
  });

  it('finds the saved place behind a saved row', () => {
    places.saved = [savedPlace('a', 'Hytta'), savedPlace('b', 'Home')];
    const query = new PlaceQuery(() => false);
    query.search('Hyt');
    const first = query.first;
    expect(first?.saved).toBe(true);
    expect(first ? query.savedOf(first)?.id : null).toBe('a');
  });
});
