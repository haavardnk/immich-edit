import { asset } from '#lib/testing/assets.ts';
import { describe, expect, it } from 'vitest';
import { openHref } from './openHref';

describe('open href', () => {
  it('opens a photo in the editor and returns to the page', () => {
    expect(openHref(asset('a'), '/photos')).toBe('/assets/a?from=%2Fphotos');
  });

  it('keeps a video on the page it was opened from', () => {
    expect(openHref(asset('v', { type: 'VIDEO' }), '/photos')).toBe('/photos');
  });
});
