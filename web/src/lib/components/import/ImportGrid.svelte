<script lang="ts">
  import TileGridFrame from '#lib/components/browse/TileGridFrame.svelte';
  import ImportTile from '#lib/components/import/ImportTile.svelte';
  import { groupDays } from '#lib/browse/dayGroups.ts';
  import { moveIndex, pageRows } from '#lib/browse/gridKeys.ts';
  import { RangeHover } from '#lib/browse/rangeHover.svelte.ts';
  import { TileGrid } from '#lib/browse/tileGrid.svelte.ts';
  import { TileScroll } from '#lib/browse/tileScroll.svelte.ts';
  import type { ImportRun } from '#lib/import/run.svelte.ts';
  import type { CardScan } from '#lib/import/scan.svelte.ts';
  import type { ImportItem } from '#lib/import/shots.ts';
  import { importView } from '#lib/import/view.svelte.ts';
  import { browseView } from '#lib/stores/browseView.svelte.ts';
  import { SelectionStore } from '#lib/stores/selection.svelte.ts';
  import { onMount, untrack } from 'svelte';

  let {
    items,
    scan = null,
    run = null
  }: { items: readonly ImportItem[]; scan?: CardScan | null; run?: ImportRun | null } = $props();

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
        const dragging = marquee.dragging;
        marquee.cancel();
        return dragging;
      }
    };
    importView.grid = host;
    requestAnimationFrame(() => {
      if (importView.activeId) scroll.ensureVisible(importView.activeId);
    });
    return () => {
      if (importView.grid === host) importView.grid = null;
    };
  });
</script>

<div class="h-full overflow-y-auto overscroll-contain" data-testid="import-grid">
  <TileGridFrame {grid} pager={ALL_LOADED} selectable={scan !== null}>
    {#snippet tile(item)}
      <ImportTile
        {item}
        checked={selection.has(item.id)}
        preview={hover.preview?.has(item.id) ?? null}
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
