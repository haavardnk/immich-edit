<script lang="ts">
  import BulkDivider from '#lib/components/browse/bulk/BulkDivider.svelte';
  import BulkEditsMenu from '#lib/components/browse/bulk/BulkEditsMenu.svelte';
  import BulkMetadataMenu from '#lib/components/browse/bulk/BulkMetadataMenu.svelte';
  import BulkOrganiseMenu from '#lib/components/browse/bulk/BulkOrganiseMenu.svelte';
  import BulkSelectionEnd from '#lib/components/browse/bulk/BulkSelectionEnd.svelte';
  import BulkSelectionHead from '#lib/components/browse/bulk/BulkSelectionHead.svelte';
  import BulkTrashButton from '#lib/components/browse/bulk/BulkTrashButton.svelte';
  import BulkViewActions from '#lib/components/browse/bulk/BulkViewActions.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { SELECTION_BAR } from '#lib/browse/bulk/bulkBarFit.ts';
</script>

<div
  role="toolbar"
  aria-label="Selection actions"
  class="flex h-16 w-full min-w-0 items-center gap-1 px-3 select-none {SELECTION_BAR}"
>
  <BulkSelectionHead />
  <div {@attach bulkActions.barRef} class="ms-auto flex shrink-0 items-center gap-1">
    <BulkOrganiseMenu />
    <BulkEditsMenu />
    <BulkMetadataMenu />
    <BulkDivider />
    <BulkViewActions />
    <BulkDivider />
    <BulkSelectionEnd />
    <BulkDivider />
    <BulkTrashButton />
  </div>
</div>
