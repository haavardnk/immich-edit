import {
  visibleAssetRange,
  type AssetGridBox,
  type GridAsset
} from '#lib/browse/assetGridLayout.ts';
import type { DayGroup } from '#lib/browse/dayGroups.ts';
import { createDayGridLayout } from '#lib/browse/dayLayout.ts';
import { GridMarquee } from '#lib/browse/gridMarquee.svelte.ts';
import { watchGridZoom } from '#lib/browse/gridPinch.ts';
import { gridAnchor } from '#lib/browse/gridAnchor.ts';
import { GRID_GAP, GRID_PAD } from '#lib/browse/gridSpacing.ts';
import type { TileLayout, TileScroll } from '#lib/browse/tileScroll.svelte.ts';
import { browseView } from '#lib/stores/browseView.svelte.ts';
import type { SelectionStore } from '#lib/stores/selection.svelte.ts';
import { untrack } from 'svelte';

const OVERSCAN = 2;

export interface TileGridSource<Item> {
  items: () => readonly Item[];
  shape: (item: Item) => GridAsset;
  days: () => readonly DayGroup[] | null;
  rowHeight?: () => number | undefined;
  selection: SelectionStore;
  selectable: () => boolean;
}

export class TileGrid<Item extends { id: string }, Scroll extends TileScroll = TileScroll> {
  readonly src: TileGridSource<Item>;
  readonly scroll: Scroll;
  readonly marquee: GridMarquee;

  readonly layout: TileLayout = $derived.by(() => {
    const { items, shape, days, rowHeight } = this.src;
    const geometry = createDayGridLayout(items().map(shape), days(), {
      width: Math.max(0, this.scroll.width - GRID_PAD * 2),
      rowHeight: rowHeight?.() ?? browseView.rowHeight,
      rowTolerance: browseView.rowTolerance,
      gap: GRID_GAP,
      headerHeight: browseView.dayHeaderHeight
    });
    return { ...geometry, totalHeight: GRID_PAD * 2 + geometry.height };
  });

  readonly view = $derived.by(() => {
    const { viewTop, height } = this.scroll;
    return visibleAssetRange(
      this.layout,
      viewTop - GRID_PAD,
      viewTop + height - GRID_PAD,
      OVERSCAN
    );
  });

  readonly tiles = $derived.by(() =>
    this.src
      .items()
      .slice(this.view.startIndex, this.view.endIndex)
      .flatMap((item, offset): { item: Item; box: AssetGridBox }[] => {
        const box = this.layout.boxes[this.view.startIndex + offset];
        return box ? [{ item, box }] : [];
      })
  );

  constructor(src: TileGridSource<Item>, scroll: (layout: () => TileLayout) => Scroll) {
    this.src = src;
    this.scroll = scroll(() => this.layout);
    this.marquee = new GridMarquee({
      selection: src.selection,
      items: src.items,
      layout: () => this.layout,
      pad: GRID_PAD,
      enabled: src.selectable
    });
  }

  attach = (root: HTMLElement): (() => void) => untrack(() => this.#attach(root));

  #attach(root: HTMLElement): () => void {
    const detach = this.scroll.attach(root);
    const scroller = this.scroll.parent;
    const stop = scroller ? [watchGridZoom(scroller), this.marquee.attach(root, scroller)] : [];
    const release = gridAnchor.attach(this.scroll.holdAnchor);
    return () => {
      release();
      stop.forEach((end) => end());
      detach();
    };
  }
}
