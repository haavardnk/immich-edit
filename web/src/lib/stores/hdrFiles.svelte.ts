import { listHdrFiles } from '#lib/api/hdrFiles.ts';
import { SvelteSet } from 'svelte/reactivity';

export const SCAN_POLL_MS = 15_000;

type Lister = typeof listHdrFiles;

export class HdrFilesStore {
  readonly #ids = new SvelteSet<string>();
  #list: Lister;
  #loading: Promise<void> | null = null;
  #loaded = false;

  constructor(list: Lister = listHdrFiles) {
    this.#list = list;
  }

  has(sourceId: string): boolean {
    return this.#ids.has(sourceId);
  }

  loadOnce(): Promise<void> {
    if (this.#loaded) return Promise.resolve();
    this.#loading ??= this.#refresh().finally(() => {
      this.#loaded = true;
      this.#loading = null;
    });
    return this.#loading;
  }

  async #refresh(): Promise<void> {
    try {
      const { ids, scanning } = await this.#list();
      this.#apply(ids);
      if (scanning) setTimeout(() => void this.#refresh(), SCAN_POLL_MS);
    } catch {
      return;
    }
  }

  #apply(ids: readonly string[]): void {
    const next = new Set(ids);
    for (const id of this.#ids) if (!next.has(id)) this.#ids.delete(id);
    for (const id of next) this.#ids.add(id);
  }
}

export const hdrFiles = new HdrFilesStore();
