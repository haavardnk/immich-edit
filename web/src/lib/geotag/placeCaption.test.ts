import { placeCaption } from '#lib/geotag/placeCaption.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import { afterEach, describe, expect, it } from 'vitest';

const SANDSLI = {
  lat: 60.2983,
  lon: 5.3006,
  city: 'Sandsli',
  state: 'Vestland',
  country: 'Norway'
};

function ids(count: number): string[] {
  return Array.from({ length: count }, (_, i) => `a${i}`);
}

function listed(...types: ('IMAGE' | 'VIDEO')[]): void {
  browsing.assets = types.map((type, i) => ({ id: `a${i}`, type }) as AssetSummary);
}

describe('placeCaption', () => {
  afterEach(() => {
    browsing.assets = [];
  });

  it('reads the photo count, then the region', () => {
    listed(...Array<'IMAGE'>(3).fill('IMAGE'));
    expect(placeCaption(ids(3), SANDSLI)).toBe('3 photos · Sandsli, Vestland, Norway');
    expect(placeCaption(ids(1), SANDSLI)).toBe('1 photo · Sandsli, Vestland, Norway');
  });

  it('names videos and mixed or unlisted markers', () => {
    listed('VIDEO', 'VIDEO', 'IMAGE');
    expect(placeCaption(ids(2), SANDSLI)).toBe('2 videos · Sandsli, Vestland, Norway');
    expect(placeCaption(ids(3), SANDSLI)).toBe('3 items · Sandsli, Vestland, Norway');
    expect(placeCaption(ids(4), SANDSLI)).toBe('4 items · Sandsli, Vestland, Norway');
  });

  it('says no photos rather than zero', () => {
    expect(placeCaption([], SANDSLI)).toBe('No photos · Sandsli, Vestland, Norway');
  });

  it('falls back to coordinates when the spot has no region', () => {
    listed('IMAGE', 'IMAGE', 'IMAGE');
    const sea = { lat: -33.5, lon: -12.25, city: null, state: null, country: null };
    expect(placeCaption(ids(3), sea)).toBe('3 photos · 33.5000° S, 12.2500° W');
  });
});
