import { afterEach, describe, expect, it } from 'vitest';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { asset } from '#lib/testing/assets.ts';
import { listedCount, listedNoun } from './listedMedia';

afterEach(() => browsing.clear());

describe('listed media', () => {
  it('names the listed assets behind the ids', () => {
    browsing.set([asset('a'), asset('b', { type: 'VIDEO' }), asset('c', { type: 'VIDEO' })]);
    expect(listedNoun(['a'])).toBe('photo');
    expect(listedNoun(['b', 'c'])).toBe('video');
    expect(listedCount(['a', 'b'])).toBe('2 items');
    expect(listedCount(['b'], 4)).toBe('4 videos');
  });

  it('calls ids outside the list photos', () => {
    expect(listedCount(['gone'])).toBe('1 photo');
  });

  it('names ids outside the list by the unlisted noun when asked', () => {
    browsing.set([asset('a'), asset('b', { type: 'VIDEO' })]);
    expect(listedNoun(['a', 'gone'], { unlisted: 'item' })).toBe('item');
    expect(listedCount(['gone'], 1, { unlisted: 'item' })).toBe('1 item');
    expect(listedCount(['b'], 1, { unlisted: 'item' })).toBe('1 video');
    expect(listedCount(['a', 'a'], 2, { unlisted: 'item' })).toBe('2 photos');
  });
});
