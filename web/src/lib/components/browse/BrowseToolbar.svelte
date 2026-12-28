<script lang="ts">
  import FilterToggle from '#lib/components/browse/FilterToggle.svelte';
  import GridSizeButtons from '#lib/components/browse/GridSizeButtons.svelte';
  import SortMenu from '#lib/components/browse/SortMenu.svelte';
  import TileOverlayMenu from '#lib/components/browse/overlay/TileOverlayMenu.svelte';
  import { browseControls } from '#lib/stores/browseControls.svelte.ts';
  import { browseView } from '#lib/stores/browseView.svelte.ts';
  import { EDIT_SORT_ICONS, EDIT_SORT_LABELS } from '#lib/browse/sortOptions.ts';
  import { IconButton } from '@immich/ui';
  import { mdiClose } from '@mdi/js';

  let { sortBasis }: { sortBasis: 'capture' | 'edit' | null } = $props();

  const editSortLabel = $derived(EDIT_SORT_LABELS[browseControls.sortDir]);

  function toggleDir(): void {
    browseControls.setSortDir(browseControls.sortDir === 'asc' ? 'desc' : 'asc');
  }
</script>

<div class="flex items-center gap-0.5">
  <GridSizeButtons />
  <TileOverlayMenu />
</div>

<div class="mx-1 h-4 w-px bg-hairline"></div>

{#if !browseControls.isDefault}
  <IconButton
    size="small"
    variant="ghost"
    color="secondary"
    icon={mdiClose}
    title="Reset filters & sort"
    aria-label="Reset filters and sort"
    onclick={() => browseControls.reset()}
  />
{/if}

{#if sortBasis === 'capture'}
  <SortMenu />
{:else if sortBasis === 'edit'}
  <IconButton
    size="small"
    variant="ghost"
    color="secondary"
    icon={EDIT_SORT_ICONS[browseControls.sortDir]}
    title={editSortLabel}
    aria-label={editSortLabel}
    onclick={toggleDir}
  />
{/if}

{#if !browseView.filtersOpen}
  <FilterToggle size="small" />
{/if}
