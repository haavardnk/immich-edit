<script lang="ts">
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { NOT_OWNER_TRASH } from '#lib/browse/bulk/bulkMarks.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { IconButton } from '@immich/ui';
  import { mdiTrashCanOutline } from '@mdi/js';

  const scope = bulkScope;
  const photos = $derived(scope.targetCount === 1 ? 'this photo' : 'selected photos');
  const title = $derived(hint(`Move ${photos} to the Immich trash`, 'trash'));
</script>

{#if layout.mode === 'touch'}
  <IconButton
    size="medium"
    variant="ghost"
    color="secondary"
    shape="round"
    class="size-11 shrink-0 {scope.trashable ? '' : 'opacity-50'}"
    icon={mdiTrashCanOutline}
    {title}
    aria-label="Move to Immich trash"
    aria-disabled={!scope.trashable || undefined}
    disabled={bulkActions.metaBusy}
    onclick={bulkActions.trash}
  />
{:else}
  <DisabledReason locked={!scope.trashable} reason={NOT_OWNER_TRASH} class="flex shrink-0">
    <IconButton
      size="small"
      variant="ghost"
      color="secondary"
      icon={mdiTrashCanOutline}
      {title}
      aria-label="Move to Immich trash"
      disabled={bulkActions.metaBusy || !scope.trashable}
      onclick={bulkActions.trash}
    />
  </DisabledReason>
{/if}
