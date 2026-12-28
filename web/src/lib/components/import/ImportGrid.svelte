<script lang="ts">
  import TileGridFrame from '#lib/components/browse/TileGridFrame.svelte';
  import ImportTile from '#lib/components/import/ImportTile.svelte';
  import { groupDays } from '#lib/browse/dayGroups.ts';
  import { moveIndex, pageRows } from '#lib/browse/gridKeys.ts';
  import { RangeHover } from '#lib/browse/rangeHover.svelte.ts';
  import { TileGrid } from '#lib/browse/tileGrid.svelte.ts';
  import { TileScroll } from '#lib/browse/tileScroll.svelte.ts';
  import { GRID_PAD } from '#lib/browse/gridSpacing.ts';
  import { gridPinch } from '#lib/browse/gridPinch.ts';
  import { TouchRange } from '#lib/browse/touchRange.svelte.ts';
  import { gestures } from '#lib/gestures/gestures.ts';
  import type { ImportRun } from '#lib/import/run.svelte.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import type { ImportItem } from '#lib/import/shots.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { browseView } from '#lib/stores/browseView.svelte.ts';
  import { SelectionStore } from '#lib/stores/selection.svelte.ts';
  import { onMount, untrack, type Snippet } from 'svelte';

  let {
    items,
    scan = null,
    run = null,
    head
  }: {
    items: readonly ImportItem[];
    scan?: CardScan | null;
    run?: ImportRun | null;
    head?: Snippet;
  } = $props();

  const ALL_LOADED = {
    hasMore: false,
    hasPrevious: false,
    requestMore: () => Promise.resolve(false),
    requestPrevious: () => Promise.resolve(false)
  };

  const days = $derived(groupDays(items));
  const selection = untrack(() => scan?.selection) ?? new SelectionStore();
  const grid = new TileGrid(
    {
      items: () => items,
      shape: (item) => item.shape,
      days: () => days,
      selection,
      selectable: () => scan !== null
    },
    (layout) => new TileScroll({ items: () => items, layout, activeId: () => importView.activeId })
  );
  const { scroll, marquee } = grid;
  const hover = new RangeHover((id) => scan?.rangeTo(id) ?? selection.selected);
  const range = new TouchRange({
    selection,
    items: () => items,
    layout: () => grid.layout,
    pad: GRID_PAD,
    root: () => scroll.element,
    scroller: () => scroll.parent,
    onpick: (id) => (importView.activeId = id)
  });
  const preview = $derived(range.preview ?? hover.preview);
  const touch = gestures({
    touchAction: 'pan-y',
    pointerTypes: ['touch'],
    recognizers: [gridPinch(() => true), range.recognizer(() => scan !== null)]
  });

  function move(key: string): void {
    const target = moveIndex(key, {
      ...ALL_LOADED,
      layout: grid.layout,
      count: items.length,
      cursor: importView.index,
      selecting: true,
      pageRows: pageRows(scroll.height, browseView.rowHeight)
    });
    const id = items[target.kind === 'index' ? target.index : 0]?.id;
    if (!id) return;
    importView.activeId = id;
    scroll.ensureVisible(id);
  }

  onMount(() => {
    const host = {
      move,
      scrollTo: (id: string) => scroll.scrollToAsset(id, 'smooth'),
      cancelDrag: () => {
        const dragging = marquee.dragging || range.dragging;
        marquee.cancel();
        range.cancel();
        return dragging;
      }
    };
    importView.grid = host;
    requestAnimationFrame(() => {
      if (importView.activeId) scroll.ensureVisible(importView.activeId);
    });
    return () => {
      range.cancel();
      if (importView.grid === host) importView.grid = null;
    };
  });
</script>

<div class="h-full overflow-y-auto overscroll-contain" data-testid="import-grid">
  {@render head?.()}
  <TileGridFrame
    {grid}
    pager={ALL_LOADED}
    selectable={scan !== null}
    checks={scan !== null && layout.mode === 'touch'}
    {touch}
    guard={range.guard}
  >
    {#snippet tile(item)}
      <ImportTile
        {item}
        checked={selection.has(item.id)}
        preview={preview?.has(item.id) ?? null}
        current={importView.activeId === item.id}
        progress={run?.progress.get(item.id) ?? null}
        onCheck={(extend) => scan?.check(item.id, extend)}
        onActivate={() => (importView.activeId = item.id)}
        onOpen={() => importView.open(item.id)}
        onHover={(over) => (over ? hover.enter(item.id) : hover.leave(item.id))}
      />
    {/snippet}
  </TileGridFrame>
</div>
