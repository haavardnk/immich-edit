<script lang="ts">
  import { onMount } from 'svelte';
  import type { AssetSummary } from '#lib/types/album.ts';
  import GridTile from '#lib/components/browse/GridTile.svelte';
  import RangeBubble from '#lib/components/browse/RangeBubble.svelte';
  import TileGridFrame from '#lib/components/browse/TileGridFrame.svelte';
  import { selection } from '#lib/stores/selection.svelte.ts';
  import { places } from '#lib/stores/places.svelte.ts';
  import { browsing } from '#lib/stores/browsing.svelte.ts';
  import { browseView } from '#lib/stores/browseView.svelte.ts';
  import { browseControls } from '#lib/stores/browseControls.svelte.ts';
  import { hides } from '#lib/browse/loadedFilter.ts';
  import { gridHost } from '#lib/commands/grid/gridHost.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { groupDays } from '#lib/browse/dayGroups.ts';
  import { GridScroll } from '#lib/browse/gridScroll.svelte.ts';
  import { GridSelectAll } from '#lib/browse/gridSelectAll.svelte.ts';
  import { gridMover } from '#lib/browse/gridMove.ts';
  import { gridPinch } from '#lib/browse/gridPinch.ts';
  import { GRID_PAD } from '#lib/browse/gridSpacing.ts';
  import { RangeHover } from '#lib/browse/rangeHover.svelte.ts';
  import { tileFacts } from '#lib/browse/tileFacts.svelte.ts';
  import { TileGrid } from '#lib/browse/tileGrid.svelte.ts';
  import { TouchRange } from '#lib/browse/touchRange.svelte.ts';
  import { gestures } from '#lib/gestures/gestures.ts';
  import { tileDrag } from '#lib/browse/tileDrag.ts';

  let {
    assets,
    total,
    loadingMore = false,
    loadingPrevious = false,
    dayHeaders = false,
    rowHeight,
    onLoadMore,
    onLoadPrevious,
    onLoadAll
  }: {
    assets: AssetSummary[];
    total?: number;
    loadingMore?: boolean;
    loadingPrevious?: boolean;
    dayHeaders?: boolean;
    rowHeight?: number;
    onLoadMore?: () => void;
    onLoadPrevious?: () => void;
    onLoadAll?: (signal: AbortSignal) => Promise<boolean>;
  } = $props();

  const items = $derived(assets.filter((a) => !hides(browseControls.filters, a)));

  const days = $derived(dayHeaders ? groupDays(items, places.saved) : null);

  const grid = new TileGrid(
    {
      items: () => items,
      shape: (asset) => asset,
      days: () => days,
      rowHeight: () => rowHeight,
      selection,
      selectable: () => idle()
    },
    (layout) =>
      new GridScroll({
        items: () => items,
        layout,
        loadMore: () => onLoadMore,
        loadPrevious: () => onLoadPrevious,
        loadingMore: () => loadingMore,
        loadingPrevious: () => loadingPrevious
      })
  );
  const { scroll, marquee } = grid;

  const facts = tileFacts(() => grid.tiles.map(({ item }) => item.id));

  const selectAll = new GridSelectAll({
    items: () => items,
    loadingMore: () => loadingMore,
    loadAll: () => onLoadAll
  });

  const move = gridMover({
    items: () => items,
    layout: () => grid.layout,
    viewHeight: () => scroll.height,
    reveal: scroll.ensureVisible
  });

  const idle = (): boolean => browseView.loupeId === null && !selectAll.busy;

  const range = new TouchRange({
    selection,
    items: () => items,
    layout: () => grid.layout,
    pad: GRID_PAD,
    root: () => scroll.element,
    scroller: () => scroll.parent,
    onpick: (id) => browseView.setActive(id),
    place: tileDrag()?.touch ?? null
  });

  const rangeBox = $derived.by(() => {
    const target = range.target;
    if (!target || range.added <= 0) return null;
    return grid.layout.boxes[items.findIndex((asset) => asset.id === target)] ?? null;
  });

  const ids = $derived(items.map((asset) => asset.id));
  const hover = new RangeHover((id) => selection.rangeTarget(ids, id));
  const preview = $derived(selectAll.busy ? null : (range.preview ?? hover.preview));

  const touchGestures = gestures({
    touchAction: 'pan-y',
    pointerTypes: ['touch'],
    recognizers: [gridPinch(idle), range.recognizer(idle)]
  });

  onMount(() =>
    gridHost.attach({
      items: () => items,
      selectingAll: () => selectAll.busy,
      selectAll: selectAll.run,
      cancelSelectAll: selectAll.cancel,
      move,
      reveal: scroll.ensureVisible,
      scrollTo: scroll.scrollToAsset,
      dragging: () => marquee.dragging || range.dragging,
      cancelDrag: () => {
        marquee.cancel();
        range.cancel();
      }
    })
  );

  onMount(() =>
    bulkScope.attach({
      items: () => items,
      selectingAll: () => selectAll.busy,
      selectAll: selectAll.run,
      cancelSelectAll: selectAll.cancel,
      partial: () => onLoadMore !== undefined || onLoadPrevious !== undefined,
      loadingMore: () => loadingMore,
      total: () => total,
      preview: () => range.preview
    })
  );

  onMount(() => () => {
    range.cancel();
    selection.exitMode();
  });
</script>

{#if loadingPrevious}
  <div class="pointer-events-none sticky top-0 z-10 h-0">
    <div
      class="mx-auto mt-2 w-max rounded-full bg-light-50 px-3 py-1 text-xs text-dark/65 shadow-md"
      role="status"
    >
      Loading earlier photos…
    </div>
  </div>
{/if}
<TileGridFrame
  {grid}
  pager={browsing}
  locked={selectAll.busy}
  touch={touchGestures}
  guard={range.guard}
>
  {#snippet tile(asset, box)}
    <GridTile
      {asset}
      {box}
      facts={facts(asset.id)}
      selectingAll={selectAll.busy}
      {preview}
      {hover}
      onRange={(id) => selection.range(ids, id)}
    />
  {/snippet}
  {#if rangeBox}
    <RangeBubble box={rangeBox} pad={GRID_PAD} added={range.added} />
  {/if}
</TileGridFrame>
{#if loadingMore}
  <div class="py-4 text-center text-xs text-muted" role="status">Loading more photos…</div>
{/if}
