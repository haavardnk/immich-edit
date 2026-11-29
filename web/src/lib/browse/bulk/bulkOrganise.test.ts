import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { COMPARE_PANES, compare } from '#lib/stores/compare.svelte.ts';
import { selection } from '#lib/stores/selection.svelte.ts';
import { asset } from '#lib/testing/assets.ts';
import { album } from '#lib/testing/albums.ts';
import type { AlbumSummary } from '#lib/types/album.ts';
import { bulkActions } from './bulkActions.svelte';
import { bulkOrganise } from './bulkOrganise.svelte';
import { bulkScope } from './bulkScope.svelte';

const viewed = vi.hoisted(() => ({ album: null as AlbumSummary | null }));

vi.mock('#lib/browse/viewedAlbum.ts', () => ({
  editableViewedAlbum: () => viewed.album
}));

const ITEMS = ['a', 'b', 'c', 'd'].map((id) => asset(id));
let detach = (): void => {};

beforeEach(() => {
  selection.clear();
  viewed.album = null;
  detach = bulkScope.attach({
    items: () => ITEMS,
    selectingAll: () => false,
    selectAll: async () => true,
    cancelSelectAll: () => {},
    partial: () => false,
    loadingMore: () => false,
    total: () => ITEMS.length
  });
});

afterEach(() => {
  detach();
  vi.restoreAllMocks();
});

describe('bulkOrganise', () => {
  it('marks only tags as owner only', () => {
    selection.replace(['a']);
    expect(bulkOrganise.albums).toMatchObject({
      picker: 'albums',
      ownerOnly: false,
      disabled: false
    });
    expect(bulkOrganise.tags).toMatchObject({ picker: 'tags', ownerOnly: true, disabled: false });
  });

  it('offers remove only inside an album the user can edit', () => {
    selection.replace(['a', 'b']);
    expect(bulkOrganise.remove).toBeNull();

    const norway = album('album-1', { albumName: 'Norway 2026' });
    viewed.album = norway;
    selection.replace(['a']);
    const remove = vi.spyOn(bulkActions, 'removeFromAlbum').mockResolvedValue(true);
    expect(bulkOrganise.remove).toMatchObject({
      label: 'Remove from Norway 2026',
      albumName: 'Norway 2026',
      detail: null,
      disabled: false
    });
    bulkOrganise.remove?.run();
    expect(remove).toHaveBeenCalledWith(norway);
  });

  it('offers compare for two selected photos and survey from three', () => {
    selection.replace(['a']);
    expect(bulkOrganise.multi).toMatchObject({ bind: 'enterCompare', disabled: true });

    selection.replace(['a', 'b']);
    expect(bulkOrganise.multi).toMatchObject({ label: 'Compare', disabled: false, detail: null });

    selection.replace(['a', 'b', 'c']);
    expect(bulkOrganise.multi).toMatchObject({
      bind: 'enterSurvey',
      label: 'Survey',
      disabled: false
    });
  });

  it('falls back to compare when the screen fits only two panes', () => {
    const release = compare.limitBy(() => COMPARE_PANES);
    selection.replace(['a', 'b', 'c']);
    expect(bulkOrganise.multi).toMatchObject({ label: 'Compare', detail: 'first 2' });
    release();
  });

  it('runs the chosen multi view on the selection', () => {
    const multi = vi.spyOn(bulkActions, 'multi').mockImplementation(() => {});
    selection.replace(['a', 'b', 'c']);
    bulkOrganise.multi.run();
    expect(multi).toHaveBeenCalledWith('survey');
  });
});
