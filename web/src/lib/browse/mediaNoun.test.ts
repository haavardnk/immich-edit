import { describe, expect, it } from 'vitest';
import { asset } from '#lib/testing/assets.ts';
import { filterNoun, mediaCount, nounOf } from './mediaNoun';

const PHOTO = asset('photo');
const VIDEO = asset('clip', { type: 'VIDEO' });

describe('media nouns', () => {
  it('names photos, videos, or items for a mix', () => {
    expect(nounOf([])).toBe('photo');
    expect(nounOf([PHOTO, PHOTO])).toBe('photo');
    expect(nounOf([VIDEO])).toBe('video');
    expect(nounOf([PHOTO, VIDEO])).toBe('item');
  });

  it('counts with the noun the assets earn', () => {
    expect(mediaCount([PHOTO])).toBe('1 photo');
    expect(mediaCount([VIDEO, VIDEO])).toBe('2 videos');
    expect(mediaCount([PHOTO, VIDEO], 5)).toBe('5 items');
  });

  it('names what a media filter shows', () => {
    expect(filterNoun('all')).toBe('item');
    expect(filterNoun('photos')).toBe('photo');
    expect(filterNoun('videos')).toBe('video');
  });
});
