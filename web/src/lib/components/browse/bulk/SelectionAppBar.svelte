<script lang="ts">
  import FilterToggle from '#lib/components/browse/FilterToggle.svelte';
  import BulkDivider from '#lib/components/browse/bulk/BulkDivider.svelte';
  import BulkEditsMenu from '#lib/components/browse/bulk/BulkEditsMenu.svelte';
  import BulkMetadataMenu from '#lib/components/browse/bulk/BulkMetadataMenu.svelte';
  import BulkOrganiseMenu from '#lib/components/browse/bulk/BulkOrganiseMenu.svelte';
  import BulkSelectionEnd from '#lib/components/browse/bulk/BulkSelectionEnd.svelte';
  import BulkSelectionHead from '#lib/components/browse/bulk/BulkSelectionHead.svelte';
  import BulkTrashButton from '#lib/components/browse/bulk/BulkTrashButton.svelte';
  import BulkViewActions from '#lib/components/browse/bulk/BulkViewActions.svelte';
  import ViewToggle from '#lib/components/browse/view/ViewToggle.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { SELECTION_BAR, SPLIT } from '#lib/browse/bulk/bulkBarFit.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { SelectionSplit } from '#lib/browse/bulk/selectionSplit.svelte.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { closeOnBack } from '#lib/utils/backLayer.svelte.ts';

  const split = new SelectionSplit();

  closeOnBack(bulkActions.clear, () => bulkScope.selecting);
</script>

<div
  {@attach split.measure}
  role="toolbar"
  aria-label="Selection actions"
  data-split={split.split || undefined}
  class="flex w-full min-w-0 items-center gap-1 px-1.5 py-1 select-none {SPLIT.bar} {SELECTION_BAR}"
>
  <BulkSelectionHead />
  <div class="ms-auto flex shrink-0 items-center gap-1 {SPLIT.row}">
    <div {@attach bulkActions.barRef} class="flex shrink-0 items-center gap-1.5 {SPLIT.contents}">
      <BulkOrganiseMenu />
      <BulkEditsMenu />
      <BulkMetadataMenu />
    </div>
    <BulkDivider class={SPLIT.hidden} />
    <BulkViewActions chip />
    <BulkDivider class={SPLIT.hidden} />
  </div>
  <BulkSelectionEnd />
  <BulkDivider />
  <BulkTrashButton />
  {#if layout.wide}
    <BulkDivider />
    <ViewToggle />
    <FilterToggle />
  {/if}
</div>
