<script lang="ts" generics="Item extends { id: string }">
  import GridDayHeaders from '#lib/components/browse/GridDayHeaders.svelte';
  import GridSizeHud from '#lib/components/browse/GridSizeHud.svelte';
  import MarqueeBox from '#lib/components/browse/MarqueeBox.svelte';
  import type { AssetGridBox } from '#lib/browse/assetGridLayout.ts';
  import { GRID_PAD } from '#lib/browse/gridSpacing.ts';
  import type { DayPager } from '#lib/browse/selectDay.ts';
  import type { TileGrid } from '#lib/browse/tileGrid.svelte.ts';
  import type { TileScroll } from '#lib/browse/tileScroll.svelte.ts';
  import type { Snippet } from 'svelte';
  import type { Attachment } from 'svelte/attachments';

  let {
    grid,
    pager,
    locked = false,
    selectable = true,
    checks = false,
    touch,
    guard,
    tile,
    children
  }: {
    grid: TileGrid<Item, TileScroll>;
    pager: DayPager;
    locked?: boolean;
    selectable?: boolean;
    checks?: boolean;
    touch?: Attachment<HTMLElement>;
    guard?: Attachment<HTMLElement>;
    tile: Snippet<[Item, AssetGridBox]>;
    children?: Snippet;
  } = $props();

  const items = $derived(grid.src.items());
  const days = $derived(grid.src.days());
</script>

<div
  {@attach grid.attach}
  {@attach touch}
  {@attach guard}
  class="relative select-none"
  style:height="{grid.layout.totalHeight}px"
>
  {#if days}
    <GridDayHeaders
      selection={grid.src.selection}
      {pager}
      headers={grid.layout.headers}
      {days}
      {items}
      startIndex={grid.view.startIndex}
      endIndex={grid.view.endIndex}
      pad={GRID_PAD}
      {locked}
      {selectable}
      {checks}
    />
  {/if}
  {#each grid.tiles as { item, box } (item.id)}
    <div
      class="absolute"
      style:top="{GRID_PAD + box.top}px"
      style:left="{GRID_PAD + box.left}px"
      style:width="{box.width}px"
      style:height="{box.height}px"
    >
      {@render tile(item, box)}
    </div>
  {/each}
  <MarqueeBox marquee={grid.marquee} />
  {@render children?.()}
</div>
<GridSizeHud />
