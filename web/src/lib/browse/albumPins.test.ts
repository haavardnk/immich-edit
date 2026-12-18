import { album } from '#lib/testing/albums.ts';
import { describe, expect, it } from 'vitest';
import { albumEntries, pinnedFirst } from './albumPins';

const NORWAY = album('norway');
const FAMILY = album('family', { isPinned: true });
const FILM = album('film');
const PRINTS = album('prints', { isPinned: true });

describe('album pins', () => {
  it('moves pinned albums first and keeps the order within each group', () => {
    expect(pinnedFirst([NORWAY, FAMILY, FILM, PRINTS]).map(({ id }) => id)).toEqual([
      'family',
      'prints',
      'norway',
      'film'
    ]);
  });

  it('heads the groups only when something is pinned and grouping is on', () => {
    const keys = (grouped: boolean, albums = [FAMILY, NORWAY]) =>
      albumEntries(albums, grouped).map(({ key }) => key);
    expect(keys(true)).toEqual(['pinned', 'family', 'albums', 'norway']);
    expect(keys(false)).toEqual(['family', 'norway']);
    expect(keys(true, [NORWAY, FILM])).toEqual(['norway', 'film']);
    expect(keys(true, [FAMILY])).toEqual(['pinned', 'family']);
  });
});
