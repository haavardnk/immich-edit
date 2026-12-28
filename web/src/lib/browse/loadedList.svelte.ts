import { arrangeLoaded } from '#lib/browse/loadedFilter.ts';
import type { SortKey } from '#lib/browse/sortAssets.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import { untrack } from 'svelte';

export class LoadedList {
  shown = $state<AssetSummary[]>([]);
  #all = $state<AssetSummary[]>([]);
  #listed = new Set<string>();
  #gone = new Set<string>();
  #key: () => SortKey;
  #restore = this.#restorer();

  constructor(key: () => SortKey) {
    this.#key = key;
  }

  set = (assets: AssetSummary[]): void => {
    this.#listed.clear();
    this.#gone.clear();
    this.#restore = this.#restorer();
    this.shown = [];
    this.#all = assets;
  };

  arrange = (): void => {
    untrack(this.#noteChanges);
    const kept = this.#all.filter(({ id }) => !this.#gone.has(id));
    const next = arrangeLoaded(kept, this.#key());
    this.#listed = new Set(next.map(({ id }) => id));
    this.shown = next;
    untrack(() => browsing.arrange(this.shown, this.#restore));
  };

  #restorer(): (assets: AssetSummary[]) => void {
    return (assets) => {
      for (const { id } of assets) this.#gone.delete(id);
      this.arrange();
    };
  }

  #noteChanges = (): void => {
    const left = new Set(this.shown.map(({ id }) => id));
    for (const id of this.#listed) {
      if (left.has(id)) this.#gone.delete(id);
      else this.#gone.add(id);
    }
    this.shown.forEach((asset, index) => {
      if (this.#listed.has(asset.id) || this.#all.some(({ id }) => id === asset.id)) return;
      const before = this.shown[index - 1]?.id;
      this.#all.splice(this.#all.findIndex(({ id }) => id === before) + 1, 0, asset);
    });
  };
}
