import { album as albumFixture } from '#lib/testing/albums.ts';
import type { AlbumSummary } from '#lib/types/album.ts';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  getAlbum: vi.fn<(id: string) => Promise<AlbumSummary>>(),
  updateAlbum: vi.fn<(id: string, patch: unknown) => Promise<AlbumSummary>>(),
  deleteAlbum: vi.fn<(id: string) => Promise<void>>(),
  leaveAlbum: vi.fn<(id: string) => Promise<void>>(),
  clear: vi.fn()
}));

vi.mock('#lib/api/albums.ts', () => ({
  getAlbum: h.getAlbum,
  updateAlbum: h.updateAlbum,
  deleteAlbum: h.deleteAlbum,
  leaveAlbum: h.leaveAlbum
}));
vi.mock('#lib/stores/assetAlbums.svelte.ts', () => ({ assetAlbums: { clear: h.clear } }));
vi.mock('#lib/stores/metadataConsent.svelte.ts', () => ({
  metadataConsent: { gate: vi.fn(async () => true) }
}));

const NORWAY = albumFixture('norway', { albumName: 'Norway' });
const FAMILY = albumFixture('family', { albumName: 'Family' });

beforeEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
});

async function store() {
  return (await import('#lib/stores/album.svelte.ts')).album;
}

describe('album store', () => {
  it('shows a pin at once and takes it back when Immich refuses', async () => {
    const { library } = await import('#lib/stores/library.svelte.ts');
    const { toasts } = await import('#lib/stores/toasts.svelte.ts');
    const fail = vi.spyOn(toasts, 'fail').mockImplementation(() => {});
    library.putAlbum(NORWAY);
    let refuse: (error: Error) => void = () => {};
    h.updateAlbum.mockImplementationOnce(() => new Promise((_, reject) => (refuse = reject)));
    const album = await store();

    const pinning = album.setPinned(NORWAY, true);
    await vi.waitFor(() => expect(h.updateAlbum).toHaveBeenCalled());
    expect(library.albums.find(({ id }) => id === NORWAY.id)?.isPinned).toBe(true);
    refuse(new Error('offline'));

    expect(await pinning).toBe(false);
    expect(library.albums.find(({ id }) => id === NORWAY.id)?.isPinned).toBe(false);
    expect(h.updateAlbum).toHaveBeenCalledWith(NORWAY.id, { isPinned: true });
    expect(fail).toHaveBeenCalledWith('Pin album', expect.any(Error));
  });

  it('keeps the album last asked for when an earlier load answers late', async () => {
    let answer: (album: AlbumSummary) => void = () => {};
    h.getAlbum
      .mockImplementationOnce(() => new Promise((done) => (answer = done)))
      .mockResolvedValueOnce(FAMILY);
    const album = await store();
    const stale = album.load(NORWAY.id);
    await album.load(FAMILY.id);
    answer(NORWAY);
    await stale;
    expect(album.current?.id).toBe(FAMILY.id);
    expect(album.loading).toBe(false);
  });

  it('puts the open album back as it was, not the list copy, when a pin fails', async () => {
    const { library } = await import('#lib/stores/library.svelte.ts');
    library.putAlbum(NORWAY);
    const fresh = { ...NORWAY, isPinned: true, description: 'Coast' };
    h.getAlbum.mockResolvedValueOnce(fresh);
    h.updateAlbum.mockRejectedValueOnce(new Error('offline'));
    const album = await store();
    await album.load(NORWAY.id);

    expect(await album.setPinned(fresh, false)).toBe(false);
    expect(album.current).toEqual(fresh);
    expect(library.albums.find(({ id }) => id === NORWAY.id)).toEqual(NORWAY);
  });

  it('keeps the last pin when an earlier answer arrives late', async () => {
    const { library } = await import('#lib/stores/library.svelte.ts');
    library.putAlbum(NORWAY);
    let answer: (album: AlbumSummary) => void = () => {};
    let refuse: (error: Error) => void = () => {};
    h.updateAlbum
      .mockImplementationOnce(() => new Promise((done) => (answer = done)))
      .mockImplementationOnce(() => new Promise((_, reject) => (refuse = reject)));
    const album = await store();
    const pinned = () => library.albums.find(({ id }) => id === NORWAY.id)?.isPinned;

    const pin = album.setPinned(NORWAY, true);
    await vi.waitFor(() => expect(h.updateAlbum).toHaveBeenCalledTimes(1));
    const unpin = album.setPinned(NORWAY, false);
    await vi.waitFor(() => expect(h.updateAlbum).toHaveBeenCalledTimes(2));
    expect(pinned()).toBe(false);

    answer({ ...NORWAY, isPinned: true });
    await pin;
    expect(pinned()).toBe(false);

    refuse(new Error('offline'));
    await unpin;
    expect(pinned()).toBe(true);
  });

  it('refreshes the per-photo albums after a rename, delete or leave', async () => {
    h.updateAlbum.mockResolvedValue(NORWAY);
    const album = await store();
    await album.update(NORWAY.id, { description: 'Coast' });
    expect(h.clear).not.toHaveBeenCalled();
    await album.update(NORWAY.id, { albumName: 'Norway' });
    expect(await album.remove(NORWAY)).toBe(true);
    expect(await album.leave(FAMILY)).toBe(true);
    expect(h.clear).toHaveBeenCalledTimes(3);
  });
});
