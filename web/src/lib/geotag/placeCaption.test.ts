import { placeCaption } from '#lib/geotag/placeCaption.ts';
import { describe, expect, it } from 'vitest';

const SANDSLI = {
  lat: 60.2983,
  lon: 5.3006,
  city: 'Sandsli',
  state: 'Vestland',
  country: 'Norway'
};

describe('placeCaption', () => {
  it('reads the photo count, then the region', () => {
    expect(placeCaption(762, SANDSLI)).toBe('762 photos · Sandsli, Vestland, Norway');
    expect(placeCaption(1, SANDSLI)).toBe('1 photo · Sandsli, Vestland, Norway');
  });

  it('says no photos rather than zero', () => {
    expect(placeCaption(0, SANDSLI)).toBe('No photos · Sandsli, Vestland, Norway');
  });

  it('falls back to coordinates when the spot has no region', () => {
    const sea = { lat: -33.5, lon: -12.25, city: null, state: null, country: null };
    expect(placeCaption(3, sea)).toBe('3 photos · 33.5000° S, 12.2500° W');
  });
});
