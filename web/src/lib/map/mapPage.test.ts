import { MapPageState } from '#lib/map/mapPage.svelte.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { asset } from '#lib/testing/assets.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({ getMapMarkers: vi.fn() }));

vi.mock('#lib/api/map.ts', () => ({ getMapMarkers: h.getMapMarkers }));
vi.mock('#lib/map/mapFeed.svelte.ts', () => ({ MapFeed: class {} }));
vi.mock('#lib/map/unplacedFeed.svelte.ts', () => ({
  UnplacedFeed: class {
    assets: AssetSummary[] = [];
    hasMore = false;
    remove = vi.fn();
    forget = vi.fn();
  }
}));

const OSLO = { id: 'a', lat: 59.91, lon: 10.75, city: 'Oslo', state: null, country: 'Norway' };
const BERGEN = { city: 'Bergen', state: 'Vestland', country: 'Norway' };

beforeEach(() => {
  h.getMapMarkers.mockReset();
  h.getMapMarkers.mockResolvedValue([OSLO]);
});

afterEach(() => browsing.clear());

describe('map page state', () => {
  it('moves a known marker in place without reloading', async () => {
    const state = new MapPageState({});
    await state.load();
    state.move([{ id: 'a', lat: 60.39, lon: 5.32, place: BERGEN }]);
    expect(state.markers).toEqual([{ id: 'a', lat: 60.39, lon: 5.32, ...BERGEN }]);
    expect(h.getMapMarkers).toHaveBeenCalledOnce();
  });

  it('reloads when a photo without a marker gets a location', async () => {
    const state = new MapPageState({});
    await state.load();
    state.move([{ id: 'new', lat: 1, lon: 2, place: null }]);
    expect(h.getMapMarkers).toHaveBeenCalledTimes(2);
  });

  it('drops the markers of removed locations from the map and the pick', async () => {
    h.getMapMarkers.mockResolvedValue([OSLO, { ...OSLO, id: 'b' }]);
    const state = new MapPageState({});
    await state.load();
    state.pick(['a', 'b']);
    state.changed({ moved: [], removed: ['a'] });
    expect(state.markers.map((marker) => marker.id)).toEqual(['b']);
    expect(state.picked).toEqual(['b']);
    expect(state.unplaced.forget).toHaveBeenCalledOnce();
    state.changed({ moved: [], removed: ['b'] });
    expect(state.markers).toEqual([]);
    expect(state.picked).toBeNull();
    expect(h.getMapMarkers).toHaveBeenCalledOnce();
  });

  it('names what is in view and what lacks a location', async () => {
    const state = new MapPageState({});
    await state.load();
    browsing.set([asset('a', { type: 'VIDEO' })]);
    expect(state.title).toBe('1 video in view');
    state.unplaced.assets = [asset('b', { type: 'VIDEO' }), asset('c', { type: 'VIDEO' })];
    state.tab = 'unplaced';
    expect(state.title).toBe('2 videos without location');
    const feed = state.unplaced as { hasMore: boolean };
    feed.hasMore = true;
    state.tab = 'places';
    state.tab = 'unplaced';
    expect(state.title).toBe('2+ videos without location');
    state.unplaced.assets = [asset('d')];
    feed.hasMore = false;
    state.tab = 'places';
    state.tab = 'unplaced';
    expect(state.title).toBe('1 photo without location');
  });

  it('calls markers it has not loaded items', async () => {
    const state = new MapPageState({});
    await state.load();
    expect(state.title).toBe('1 item in view');
  });
});
