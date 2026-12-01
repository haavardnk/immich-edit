<script lang="ts">
  import BrowseBarActions from '#lib/components/browse/BrowseBarActions.svelte';
  import BrowseToolbar from '#lib/components/browse/BrowseToolbar.svelte';
  import FilterChipRow from '#lib/components/browse/FilterChipRow.svelte';
  import SelectionAppBar from '#lib/components/browse/bulk/SelectionAppBar.svelte';
  import PageHeader from '#lib/components/shell/PageHeader.svelte';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { totalCountBadge, totalCountLabel } from '#lib/browse/filterChips.ts';
  import { shownNoun } from '#lib/browse/mediaFilter.ts';
  import type { MediaNoun } from '#lib/browse/mediaNoun.ts';
  import { browseControls } from '#lib/stores/browseControls.svelte.ts';
  import type { PageParent } from '#lib/components/shell/pageParent.ts';
  import type { Snippet } from 'svelte';

  let {
    title,
    parents,
    context,
    totalCount,
    hiddenCount = 0,
    noun,
    sortBasis = 'capture',
    bar,
    titleActions,
    onTrashRejected
  }: {
    title: string;
    parents?: readonly PageParent[];
    context?: string;
    totalCount?: number;
    hiddenCount?: number;
    noun?: MediaNoun;
    sortBasis?: 'capture' | 'edit' | null;
    bar?: Snippet;
    titleActions?: Snippet;
    onTrashRejected?: () => Promise<void>;
  } = $props();

  const count = $derived(
    totalCount === undefined
      ? undefined
      : totalCountLabel(totalCount, hiddenCount, noun ?? shownNoun(browseControls.filters))
  );
  const badge = $derived(
    totalCount === undefined ? undefined : totalCountBadge(totalCount, hiddenCount)
  );
</script>

{#snippet selectionBar()}
  <SelectionAppBar />
{/snippet}

<PageHeader
  {badge}
  {title}
  {parents}
  {context}
  {count}
  {bar}
  {titleActions}
  selecting={bulkScope.selecting ? selectionBar : undefined}
>
  {#snippet actions()}
    <BrowseToolbar {sortBasis} />
  {/snippet}
  {#snippet touchActions()}
    <BrowseBarActions />
  {/snippet}
</PageHeader>
{#if !(bulkScope.selecting && layout.mode === 'touch')}
  <FilterChipRow {onTrashRejected} />
{/if}
