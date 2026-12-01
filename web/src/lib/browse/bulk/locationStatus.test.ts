import { describe, expect, it } from 'vitest';
import { asset } from '#lib/testing/assets.ts';
import { northOf, savedPlace } from '#lib/testing/places.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import { locationStatus } from './locationStatus';

const BERGEN = asset('a', {
  exifInfo: { latitude: 60.39, longitude: 5.32, city: 'Bergen' } as AssetSummary['exifInfo']
});
const OSLO = asset('b', {
  exifInfo: { latitude: 59.91, longitude: 10.75, city: 'Oslo' } as AssetSummary['exifInfo']
});
const NOWHERE = asset('c', { exifInfo: null });

describe('locationStatus', () => {
  it('names the place of one photo', () => {
    expect(locationStatus([BERGEN], 1)).toBe('In Bergen');
    expect(locationStatus([NOWHERE], 1)).toBe('No location');
  });

  it('puts one photo at the saved place it lies in', () => {
    const near = northOf({ lat: 60.39, lon: 5.32 }, 120);
    const home = savedPlace('home', near, 200, 'Home');
    expect(locationStatus([BERGEN], 1, [home])).toBe('At Home · 120 m');
  });

  it('counts the located photos of a selection', () => {
    expect(locationStatus([BERGEN, OSLO, NOWHERE], 3)).toBe('2 of 3 have a location');
    expect(locationStatus([NOWHERE, NOWHERE], 2)).toBe('0 of 2 have a location');
  });

  it('says nothing while part of the selection is not loaded', () => {
    expect(locationStatus([BERGEN], 4)).toBeNull();
    expect(locationStatus([], 0)).toBeNull();
  });
});
