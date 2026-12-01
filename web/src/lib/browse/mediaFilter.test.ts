import { describe, expect, it } from 'vitest';
import { shownMedia, shownNoun } from './mediaFilter';

describe('shown media', () => {
  it('follows the media filter', () => {
    expect(shownMedia({ visibility: 'timeline', media: 'videos' })).toBe('videos');
    expect(shownNoun({ visibility: 'archive', media: 'all' })).toBe('item');
  });

  it('shows only photos among hidden assets', () => {
    expect(shownMedia({ visibility: 'hidden', media: 'all' })).toBe('photos');
    expect(shownNoun({ visibility: 'hidden', media: 'all' })).toBe('photo');
  });
});
