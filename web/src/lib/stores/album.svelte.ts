import { deleteAlbum, getAlbum, leaveAlbum, updateAlbum } from '#lib/api/albums.ts';
import { assetAlbums } from '#lib/stores/assetAlbums.svelte.ts';
import { library } from '#lib/stores/library.svelte.ts';
import { libraryChanged } from '#lib/stores/libraryChange.ts';
import { metadataConsent } from '#lib/stores/metadataConsent.svelte.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import type { AlbumPatch, AlbumSummary } from '#lib/types/album.ts';
import { errorMessage } from '#lib/utils/errors.ts';

interface PinSettled {
  listed: AlbumSummary | null;
  shown: AlbumSummary | null;
}

class AlbumStore {
  current = $state<AlbumSummary | null>(null);
  loading = $state(false);
  error = $state<string | null>(null);
  #requested: string | null = null;
  #pinning = new Map<string, PinSettled & { turn: number }>();

  async load(id: string): Promise<void> {
    if (this.current?.id === id) return;
    this.#requested = id;
    this.current = null;
    this.loading = true;
    this.error = null;
    try {
      const loaded = await getAlbum(id);
      if (this.#requested === id) this.current = loaded;
    } catch (e) {
      if (this.#requested === id) this.error = errorMessage(e);
    } finally {
      if (this.#requested === id) this.loading = false;
    }
  }

  update = async (
    id: string,
    patch: AlbumPatch,
    failure = 'Save album details'
  ): Promise<AlbumSummary | null> => {
    if (!(await metadataConsent.gate())) return null;
    try {
      const updated = await updateAlbum(id, patch);
      library.putAlbum(updated);
      if (this.current?.id === id) this.current = updated;
      if (patch.albumName !== undefined) assetAlbums.clear();
      return updated;
    } catch (e) {
      toasts.fail(failure, e);
      return null;
    }
  };

  setPinned = async (target: AlbumSummary, isPinned: boolean): Promise<boolean> => {
    if (!(await metadataConsent.gate())) return false;
    const { id } = target;
    const pending = this.#pinning.get(id);
    const turn = (pending?.turn ?? 0) + 1;
    const settled = pending ?? {
      listed: library.albums.find((album) => album.id === id) ?? null,
      shown: this.current?.id === id ? this.current : null
    };
    this.#pinning.set(id, { ...settled, turn });
    this.#showPinned(id, isPinned);
    try {
      const fresh = await updateAlbum(id, { isPinned });
      const latest = this.#pinning.get(id);
      if (latest?.turn === turn) {
        this.#pinning.delete(id);
        library.putAlbum(fresh);
        if (this.current?.id === id) this.current = fresh;
      } else if (latest) {
        this.#pinning.set(id, { ...latest, listed: fresh, shown: latest.shown && fresh });
      }
      return true;
    } catch (e) {
      const latest = this.#pinning.get(id);
      if (latest?.turn !== turn) return false;
      this.#pinning.delete(id);
      if (latest.listed) library.putAlbum(latest.listed);
      if (latest.shown && this.current?.id === id) this.current = latest.shown;
      toasts.fail(isPinned ? 'Pin album' : 'Unpin album', e);
      return false;
    }
  };

  refresh = async (id: string): Promise<void> => {
    let fresh: AlbumSummary;
    try {
      fresh = await getAlbum(id);
    } catch {
      return;
    }
    library.putAlbum(fresh);
    if (this.current?.id === id) this.current = fresh;
  };

  #showPinned(id: string, isPinned: boolean): void {
    const listed = library.albums.find((album) => album.id === id);
    if (listed) library.putAlbum({ ...listed, isPinned });
    if (this.current?.id === id) this.current = { ...this.current, isPinned };
  }

  remove = (album: AlbumSummary): Promise<boolean> => this.drop(album, deleteAlbum, 'Delete album');

  leave = (album: AlbumSummary): Promise<boolean> => this.drop(album, leaveAlbum, 'Leave album');

  private async drop(
    album: AlbumSummary,
    send: (id: string) => Promise<void>,
    failure: string
  ): Promise<boolean> {
    if (!(await metadataConsent.gate())) return false;
    try {
      await send(album.id);
    } catch (e) {
      toasts.fail(failure, e);
      return false;
    }
    library.dropAlbum(album.id);
    if (this.current?.id === album.id) this.current = null;
    assetAlbums.clear();
    libraryChanged();
    return true;
  }
}

export const album = new AlbumStore();
