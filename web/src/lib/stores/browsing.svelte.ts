import { sourceId } from '#lib/browse/assetKey.ts';
import { feedCache } from '#lib/browse/feedCache.ts';
import { hides } from '#lib/browse/loadedFilter.ts';
import type { WindowEnd } from '#lib/browse/feedWindow.ts';
import { browseControls } from '#lib/stores/browseControls.svelte.ts';
import type { AssetSummary } from '#lib/types/album.ts';

const PREFETCH_WINDOW = 10;

function runEnd(items: readonly RemovedAsset[], start: number): number {
  const master = sourceId(items[start]?.asset.id ?? '');
  let end = start;
  for (let at = start + 1; at < items.length; at += 1) {
    const item = items[at];
    const last = items[end];
    if (!item || !last || item.index !== last.index + 1 || sourceId(item.asset.id) !== master)
      break;
    end = at;
  }
  return items[end]?.index ?? -1;
}

export interface BrowsePager {
  readonly hasMore: boolean;
  readonly hasPrevious: boolean;
  readonly loadingMore: boolean;
  loadMore(): Promise<boolean>;
  loadPrevious(): Promise<boolean>;
  loadEdge(end: WindowEnd): Promise<boolean>;
  jumpTo(assetId: string, options?: { failure?: string | null }): Promise<boolean>;
  holds?(ids: readonly string[]): Promise<ReadonlySet<string>>;
}

export interface RemovedAsset {
  index: number;
  asset: AssetSummary;
}

type Restore = (assets: AssetSummary[]) => void;

export interface Removal {
  list: number;
  order: number;
  items: RemovedAsset[];
  successorSlots: number[];
}

class BrowsingStore {
  assets = $state<AssetSummary[]>([]);
  total = $state<number | undefined>(undefined);
  readonly visible = $derived(this.assets.filter((asset) => this.shows(asset)));
  private pager = $state.raw<BrowsePager | null>(null);
  private list = 0;
  private order = 0;
  private restore: Restore | null = null;

  get count(): number {
    return Math.max(
      (this.total ?? 0) - (this.assets.length - this.visible.length),
      this.visible.length
    );
  }

  get hasMore(): boolean {
    return this.pager?.hasMore ?? false;
  }

  get hasPrevious(): boolean {
    return this.pager?.hasPrevious ?? false;
  }

  get loadingMore(): boolean {
    return this.pager?.loadingMore ?? false;
  }

  set(assets: AssetSummary[], pager: BrowsePager | null = null): void {
    this.list += 1;
    this.assets = assets;
    this.pager = pager;
    this.restore = null;
  }

  arrange(assets: AssetSummary[], restore: Restore): void {
    if (this.restore !== restore) this.set(assets);
    this.restore = restore;
    this.order += 1;
    this.assets = assets;
  }

  isFeed(assets: AssetSummary[], pager: BrowsePager): boolean {
    return this.assets === assets && this.pager === pager;
  }

  clear(): void {
    this.list += 1;
    this.assets = [];
    this.total = undefined;
    this.pager = null;
    this.restore = null;
  }

  requestMore(): Promise<boolean> {
    return this.pager?.loadMore() ?? Promise.resolve(false);
  }

  requestPrevious(): Promise<boolean> {
    return this.pager?.loadPrevious() ?? Promise.resolve(false);
  }

  requestEdge(end: WindowEnd): Promise<boolean> {
    return this.pager?.loadEdge(end) ?? Promise.resolve(false);
  }

  requestReveal(id: string): Promise<boolean> {
    return this.pager?.jumpTo(id, { failure: null }) ?? Promise.resolve(false);
  }

  holds(ids: readonly string[]): Promise<ReadonlySet<string>> {
    return this.pager?.holds?.(ids) ?? Promise.resolve(new Set());
  }

  prefetchNear(id: string): void {
    const idx = this.assets.findIndex((a) => a.id === id);
    if (idx < 0) return;
    if (this.assets.length - idx <= PREFETCH_WINDOW) void this.requestMore();
    if (idx < PREFETCH_WINDOW && this.hasPrevious) void this.requestPrevious();
  }

  find(id: string): AssetSummary | null {
    return this.assets.find((asset) => asset.id === id) ?? null;
  }

  patch(id: string, fields: Partial<AssetSummary>): void {
    const current = this.find(id);
    if (current) Object.assign(current, fields);
    feedCache.clear();
  }

  insertCopy(copyId: string, source: string, label: string | null): void {
    if (this.assets.some((a) => a.id === copyId)) return;
    const start = this.assets.findIndex((a) => a.id === source);
    const origin = this.assets[start];
    if (!origin) return;
    let at = start + 1;
    while (at < this.assets.length && this.assets[at]?.copyOf === source) at += 1;
    const copy: AssetSummary = {
      ...origin,
      id: copyId,
      copyOf: source,
      copyLabel: label ?? undefined
    };
    this.assets.splice(at, 0, copy);
    feedCache.clear();
  }

  remove(id: string): void {
    const idx = this.assets.findIndex((a) => a.id === id);
    if (idx < 0) return;
    this.assets.splice(idx, 1);
    feedCache.clear();
  }

  removeMany(
    ids: ReadonlySet<string>,
    successors: ReadonlyMap<string, AssetSummary> = new Map()
  ): Removal {
    const items: RemovedAsset[] = [];
    for (let index = this.assets.length - 1; index >= 0; index -= 1) {
      const asset = this.assets[index];
      if (!asset || !ids.has(asset.id)) continue;
      this.assets.splice(index, 1);
      items.unshift({ index, asset });
    }
    const successorSlots = this.placeSuccessors(items, successors);
    if (this.total !== undefined) {
      this.total = Math.max(0, this.total - items.length + successorSlots.length);
    }
    if (items.length > 0) feedCache.clear();
    return { list: this.list, order: this.order, items, successorSlots };
  }

  reinsert(removal: Removal, keep: (asset: AssetSummary) => boolean = () => true): void {
    if (removal.list !== this.list) return;
    if (this.restore && removal.order !== this.order) {
      this.restore(removal.items.map(({ asset }) => asset).filter(keep));
      return;
    }
    let added = 0;
    for (const { index, asset } of removal.items) {
      if (!keep(asset) || this.assets.some((a) => a.id === asset.id)) continue;
      const at = index + removal.successorSlots.filter((after) => after < index).length;
      this.assets.splice(Math.min(at, this.assets.length), 0, asset);
      added += 1;
    }
    if (this.total !== undefined) this.total += added;
    if (added > 0) feedCache.clear();
  }

  prevOf(id: string): AssetSummary | null {
    const idx = this.assets.findIndex((a) => a.id === id);
    if (idx < 0) return null;
    return this.assets.slice(0, idx).findLast((asset) => this.shows(asset)) ?? null;
  }

  nextOf(id: string): AssetSummary | null {
    const idx = this.assets.findIndex((a) => a.id === id);
    if (idx < 0) return null;
    return this.assets.slice(idx + 1).find((asset) => this.shows(asset)) ?? null;
  }

  private placeSuccessors(
    items: readonly RemovedAsset[],
    successors: ReadonlyMap<string, AssetSummary>
  ): number[] {
    const slots: number[] = [];
    for (const [before, { index, asset }] of items.entries()) {
      const next = successors.get(sourceId(asset.id));
      if (!next || this.assets.some((a) => a.id === next.id)) continue;
      this.assets.splice(index - before + slots.length, 0, next);
      slots.push(runEnd(items, before));
    }
    return slots;
  }

  private shows(asset: AssetSummary): boolean {
    return !hides(browseControls.filters, asset);
  }
}

export const browsing = new BrowsingStore();
