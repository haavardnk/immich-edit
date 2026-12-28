import { observeSize } from '#lib/actions/observeSize.ts';
import { sectionTop, type DayGridLayout } from '#lib/browse/dayLayout.ts';
import { GRID_GAP, GRID_PAD } from '#lib/browse/gridSpacing.ts';
import { anchoredViewTop, zoomAnchor } from '#lib/browse/gridZoom.ts';
import type { Point } from '#lib/gestures/point.ts';
import { scrollParent } from '#lib/utils/scrollReveal.ts';
import { flushSync } from 'svelte';

export type TileLayout = DayGridLayout & { totalHeight: number };

export type TileScrollSource = {
  items: () => readonly { id: string }[];
  layout: () => TileLayout;
  activeId: () => string | null;
};

export class TileScroll<Source extends TileScrollSource = TileScrollSource> {
  width = $state(0);
  height = $state(0);
  viewTop = $state(0);
  protected src: Source;
  protected root: HTMLElement | null = null;
  protected scroller: HTMLElement | null = null;

  constructor(src: Source) {
    this.src = src;
  }

  get element(): HTMLElement | null {
    return this.root;
  }

  get parent(): HTMLElement | null {
    return this.scroller;
  }

  attach(root: HTMLElement): () => void {
    this.root = root;
    const parent = scrollParent(root);
    this.scroller = parent;
    const sizes = [root, ...(parent ? [parent] : [])].map((node) =>
      observeSize(node, this.onResize)
    );
    const onScroll = (): void => this.scrolled();
    parent?.addEventListener('scroll', onScroll, { passive: true });
    this.measure();
    return () => {
      for (const size of sizes) size?.destroy?.();
      parent?.removeEventListener('scroll', onScroll);
      this.root = null;
      this.scroller = null;
    };
  }

  measure(): void {
    const { root, scroller } = this;
    if (!root || !scroller) return;
    this.width = root.clientWidth;
    this.height = scroller.clientHeight;
    this.viewTop = scroller.getBoundingClientRect().top - root.getBoundingClientRect().top;
  }

  onResize = (): void => this.measure();

  scrollToAsset = (id: string, behavior: ScrollBehavior = 'instant'): void => {
    flushSync();
    if (!this.scroller) return;
    const top = sectionTop(this.src.layout(), this.indexOf(id));
    if (top === null) return;
    this.measure();
    this.forget();
    const target = this.scroller.scrollTop + GRID_PAD + top - this.viewTop;
    if (behavior === 'instant') this.scroller.scrollTop = target;
    else this.scroller.scrollTo({ top: target, behavior });
    this.measure();
  };

  ensureVisible = (id: string): void => {
    const box = this.src.layout().boxes[this.indexOf(id)];
    if (!this.scroller || !box) return;
    const rowTop = GRID_PAD + box.top;
    const rowBottom = rowTop + box.height;
    if (rowTop < this.viewTop) {
      this.scroller.scrollTop -= this.viewTop - rowTop + GRID_GAP;
    } else if (rowBottom > this.viewTop + this.height) {
      this.scroller.scrollTop += rowBottom - (this.viewTop + this.height) + GRID_GAP;
    }
  };

  holdAnchor = (at: Point | null): (() => void) => {
    if (!this.root || !this.scroller) return () => {};
    this.measure();
    const origin = this.root.getBoundingClientRect();
    const activeId = this.src.activeId();
    const anchor = zoomAnchor(this.src.layout(), {
      point: this.#inScroller(at)
        ? { x: at.x - origin.left - GRID_PAD, y: at.y - origin.top - GRID_PAD }
        : null,
      activeIndex: activeId === null ? -1 : this.indexOf(activeId),
      viewTop: this.viewTop - GRID_PAD,
      viewHeight: this.height
    });
    if (!anchor) return () => {};
    this.forget();
    return () => {
      flushSync();
      this.measure();
      const top = anchoredViewTop(this.src.layout(), anchor);
      if (top === null || !this.scroller) return;
      this.scroller.scrollTop += top - (this.viewTop - GRID_PAD);
      this.measure();
    };
  };

  protected indexOf(id: string): number {
    return this.src.items().findIndex((item) => item.id === id);
  }

  protected scrolled(): void {
    this.measure();
  }

  protected forget(): void {}

  #inScroller(at: Point | null): at is Point {
    if (!at || !this.scroller) return false;
    const box = this.scroller.getBoundingClientRect();
    return at.y >= box.top && at.y <= box.bottom && at.x >= box.left && at.x <= box.right;
  }
}
