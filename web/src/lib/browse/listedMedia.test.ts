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
});
