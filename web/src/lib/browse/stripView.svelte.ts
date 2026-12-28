import { observeSize } from '#lib/actions/observeSize.ts';
import type { GridAsset } from '#lib/browse/assetGridLayout.ts';
import { createFilmstripLayout, visibleFilmstripRange } from '#lib/browse/filmstripLayout.ts';
import { scrollSideways } from '#lib/input/sidewaysWheel.ts';
import { on } from 'svelte/events';

const GAP = 4;
const PAD = 8;
const OVERSCAN = 3;

export interface StripSource<Item> {
  items: () => readonly Item[];
  shape: (item: Item) => GridAsset;
  height: () => number;
  currentId: () => string | null;
}

export class StripView<Item extends { id: string }> {
  width = $state(0);
  #left = $state(0);
  #scroller = $state.raw<HTMLElement | null>(null);
  #revealed: { id: string; scroller: HTMLElement } | null = null;
  #src: StripSource<Item>;

  readonly layout = $derived.by(() =>
    createFilmstripLayout(this.#src.items().map(this.#src.shape), this.#src.height(), GAP, PAD)
  );
  readonly range = $derived.by(() =>
    visibleFilmstripRange(this.layout.boxes, this.#left, this.#left + this.width, OVERSCAN)
  );
  readonly offset = $derived(this.layout.boxes[this.range.startIndex]?.left ?? PAD);
  readonly shown = $derived.by(() =>
    this.#src
      .items()
      .slice(this.range.startIndex, this.range.endIndex)
      .map((item, i) => ({ item, width: this.layout.boxes[this.range.startIndex + i]?.width ?? 0 }))
  );

  constructor(src: StripSource<Item>) {
    this.#src = src;
    $effect(() => this.#reveal());
  }

  attach = (scroller: HTMLElement): (() => void) => {
    const measure = (): void => {
      this.width = scroller.clientWidth;
      this.#left = scroller.scrollLeft;
    };
    this.#scroller = scroller;
    const size = observeSize(scroller, measure);
    const stop = [on(scroller, 'scroll', measure), on(scroller, 'wheel', scrollSideways)];
    return () => {
      size?.destroy?.();
      stop.forEach((end) => end());
      this.#scroller = null;
    };
  };

  #reveal(): void {
    const scroller = this.#scroller;
    const id = this.#src.currentId();
    if (!scroller || !id) return;
    const box = this.layout.boxes[this.#src.items().findIndex((item) => item.id === id)];
    if (!box) return;
    if (this.#revealed?.id === id && this.#revealed.scroller === scroller) return;
    this.#revealed = { id, scroller };
    const { scrollLeft, clientWidth } = scroller;
    if (box.left >= scrollLeft && box.left + box.width <= scrollLeft + clientWidth) return;
    const target = box.left + box.width / 2 - clientWidth / 2;
    const max = Math.max(0, this.layout.width - clientWidth);
    scroller.scrollTo({ left: Math.min(Math.max(0, target), max), behavior: 'smooth' });
  }
}
