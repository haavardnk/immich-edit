import type { AssetGridBox } from '#lib/browse/assetGridLayout.ts';
import { gridPath } from '#lib/browse/gridReturn.ts';
import { GRID_PAD } from '#lib/browse/gridSpacing.ts';
import { gridViewport } from '#lib/browse/gridViewport.svelte.ts';
import {
  anchoredViewTop,
  prependedAnchor,
  zoomAnchor,
  type TileAnchor
} from '#lib/browse/gridZoom.ts';
import { TileScroll, type TileScrollSource } from '#lib/browse/tileScroll.svelte.ts';
import { browseView } from '#lib/stores/browseView.svelte.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { selection } from '#lib/stores/selection.svelte.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import { afterNavigate } from '$app/navigation';
import { untrack } from 'svelte';

const EDGE_LOAD = 400;

export type GridScrollSource = Omit<TileScrollSource, 'activeId'> & {
  items: () => readonly AssetSummary[];
  loadMore: () => (() => void) | undefined;
  loadPrevious: () => (() => void) | undefined;
  loadingMore: () => boolean;
  loadingPrevious: () => boolean;
};

export class GridScroll extends TileScroll<GridScrollSource & TileScrollSource> {
  #key = '';
  #pending: TileAnchor | null = null;
  #restored: TileAnchor | null = null;
  #top: TileAnchor | null = null;
  #knownFirst: string | null = null;
  #revealOnReturn = false;
  #revealJump: string | null = null;
  #loupeWasOpen = false;

  constructor(src: GridScrollSource) {
    super({ ...src, activeId: () => browseView.activeId });
    afterNavigate(() => {
      const path = gridPath(window.location);
      if (this.#key && this.#key !== path) {
        this.#key = path;
        browseView.setLastGridPath(path);
        this.#restored = null;
      } else if (
        this.#pending === null &&
        this.#restored &&
        this.scroller &&
        this.scroller.scrollTop === 0
      ) {
        this.#pending = this.#restored;
        this.#restored = null;
      } else {
        this.#restored = null;
      }
      this.#settle();
    });
    $effect(() => {
      void src.items().length;
      untrack(() => this.#sync());
    });
    $effect(() => {
      const open = browseView.loupeId !== null;
      if (this.#loupeWasOpen && !open) untrack(() => this.#revealActive());
      this.#loupeWasOpen = open;
    });
  }

  override attach(root: HTMLElement): () => void {
    const path = gridPath(window.location);
    if (browseView.lastGridPath !== path) {
      selection.clear();
      browseView.setActive(null);
    } else this.#revealOnReturn = true;
    this.#key = path;
    browseView.setLastGridPath(path);
    this.#pending = browseView.getGridAnchor(path);
    this.#restored = null;
    const detach = super.attach(root);
    this.#sync();
    return () => {
      detach();
      gridViewport.setTop(null);
    };
  }

  override measure(): void {
    super.measure();
    if (this.root && this.scroller) untrack(() => this.#noteTop());
  }

  override onResize = (): void => {
    this.measure();
    this.#settle();
  };

  protected override forget(): void {
    this.#pending = null;
    this.#restored = null;
  }

  #noteTop(): void {
    const anchor = zoomAnchor(this.src.layout(), {
      point: null,
      activeIndex: -1,
      viewTop: this.viewTop - GRID_PAD,
      viewHeight: this.height
    });
    const id = anchor ? this.src.items()[anchor.index]?.id : undefined;
    this.#top = anchor && id ? { ...anchor, id } : null;
    gridViewport.setTop(id ?? null);
  }

  #sync(): void {
    this.#keepTopOnPrepend();
    this.measure();
    this.#settle();
  }

  #settle(): void {
    if (!this.#laidOut()) return;
    this.#restore();
    if (this.#revealOnReturn && this.#pending === null && this.src.items().length > 0) {
      this.#revealOnReturn = !this.#revealActive();
    }
  }

  #laidOut(): boolean {
    const root = this.root;
    const parent = this.scroller;
    if (!root || !parent || parent.clientHeight <= 0) return false;
    const layout = this.src.layout();
    if (this.src.items().length > 0 && layout.boxes.length === 0) return false;
    return (
      Math.abs(root.getBoundingClientRect().height - layout.totalHeight) < 1 &&
      parent.scrollHeight + 1 >= layout.totalHeight
    );
  }

  #keepTopOnPrepend(): void {
    const ids = this.src.items().map((asset) => asset.id);
    const previous = this.#knownFirst;
    this.#knownFirst = ids[0] ?? null;
    const anchor = prependedAnchor(ids, previous, this.#top);
    const parent = this.scroller;
    if (!anchor || !parent) return;
    this.measure();
    const top = anchoredViewTop(this.src.layout(), anchor);
    if (top === null) return;
    this.forget();
    parent.scrollTop += top - (this.viewTop - GRID_PAD);
    this.measure();
  }

  #restore(): void {
    const anchor = this.#pending;
    const root = this.root;
    const parent = this.scroller;
    if (!anchor || !root || !parent) return;
    const items = this.src.items();
    if (items.length === 0) return;
    const index = items.findIndex((asset) => asset.id === anchor.id);
    if (index < 0) {
      this.#pending = null;
      return;
    }
    const layout = this.src.layout();
    const top = anchoredViewTop(layout, { ...anchor, index });
    if (top === null) return;
    this.measure();
    const max = Math.max(0, parent.scrollHeight - parent.clientHeight);
    const wanted = Math.max(0, parent.scrollTop + top - (this.viewTop - GRID_PAD));
    const target = Math.min(wanted, max);
    parent.scrollTop = target;
    this.measure();
    if (Math.abs(parent.scrollTop - target) < 1) {
      this.#pending = null;
      this.#restored = target > 0 ? anchor : null;
    }
  }

  #save(): void {
    const parent = this.scroller;
    if (!parent || !this.#key || this.#pending !== null) return;
    if (parent.scrollTop <= 0) {
      browseView.setGridAnchor(this.#key, null);
      return;
    }
    if (this.#top) browseView.setGridAnchor(this.#key, this.#top);
  }

  protected override scrolled(): void {
    this.measure();
    this.#save();
    const layout = this.src.layout();
    const more = this.src.loadMore();
    if (
      more &&
      !this.src.loadingMore() &&
      layout.totalHeight - (this.viewTop + this.height) < EDGE_LOAD
    ) {
      more();
    }
    const previous = this.src.loadPrevious();
    if (previous && !this.src.loadingPrevious() && this.viewTop - GRID_PAD < EDGE_LOAD) {
      previous();
    }
  }

  #centerIfHidden(box: AssetGridBox): void {
    const parent = this.scroller;
    if (!parent) return;
    const rowTop = GRID_PAD + box.top;
    if (rowTop + box.height > this.viewTop && rowTop < this.viewTop + this.height) return;
    const center = rowTop + box.height / 2 - this.height / 2;
    parent.scrollTop += Math.max(0, center) - this.viewTop;
    this.measure();
  }

  #revealActive(): boolean {
    const id = browseView.activeId;
    if (!id) return true;
    const index = this.src.items().findIndex((asset) => asset.id === id);
    const box = this.src.layout().boxes[index];
    if (box) {
      this.#revealJump = null;
      this.#centerIfHidden(box);
      return true;
    }
    if (this.#revealJump === id) return true;
    this.#revealJump = id;
    void browsing.requestReveal(id).then((found) => {
      if (!found && browseView.activeId === id) browseView.setActive(null);
    });
    return false;
  }
}
