import { describe, expect, it } from 'vitest';
import { ALBUM_ACTIONS, albumActionInfo, albumMenu, albumPin } from './albumActions';

describe('albumMenu', () => {
  it('limits each role to what Immich allows', () => {
    expect(albumMenu('owner', 'page')).toEqual([['rename', 'describe'], ['delete']]);
    expect(albumMenu('editor', 'page')).toEqual([['rename', 'describe'], ['leave']]);
    expect(albumMenu('viewer', 'page')).toEqual([['leave']]);
  });

  it('offers Open album only outside the album page', () => {
    expect(albumMenu('viewer', 'list')).toEqual([['open'], ['leave']]);
    expect(albumMenu('owner', 'list')[0]).toEqual(['open']);
  });

  it('puts Pin or Unpin first in the editing group for owners and editors', () => {
    expect(albumMenu('owner', 'list', 'pin')).toEqual([
      ['open'],
      ['pin', 'rename', 'describe'],
      ['delete']
    ]);
    expect(albumMenu('editor', 'page', 'unpin')).toEqual([
      ['unpin', 'rename', 'describe'],
      ['leave']
    ]);
    expect(albumPin('owner', true, false)).toBe('pin');
    expect(albumPin('editor', true, true)).toBe('unpin');
    expect(albumPin('viewer', true, false)).toBeNull();
    expect(albumPin('owner', false, true)).toBeNull();
  });

  it('notes that a pin on a shared album is for everyone in it', () => {
    expect(albumActionInfo(false).pin.note).toBeUndefined();
    expect(albumActionInfo(true).unpin.note).toBe('For everyone in this album');
    expect(albumActionInfo(true).rename).toBe(ALBUM_ACTIONS.rename);
  });

  it('marks only delete and leave as dangerous', () => {
    const danger = Object.entries(ALBUM_ACTIONS)
      .filter(([, info]) => info.danger)
      .map(([action]) => action);
    expect(danger).toEqual(['delete', 'leave']);
  });
});
