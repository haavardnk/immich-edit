<script lang="ts">
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { NOT_OWNER_TRASH } from '#lib/browse/bulk/bulkMarks.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { IconButton } from '@immich/ui';
  import { mdiTrashCanOutline } from '@mdi/js';

  const scope = bulkScope;
  const photos = $derived(scope.targetCount === 1 ? 'this photo' : 'selected photos');
</script>

<DisabledReason locked={!scope.trashable} reason={NOT_OWNER_TRASH} class="flex shrink-0">
  <IconButton
    size="small"
    variant="ghost"
    color="secondary"
    icon={mdiTrashCanOutline}
    title={hint(`Move ${photos} to the Immich trash`, 'trash')}
    aria-label="Move to Immich trash"
    disabled={bulkActions.metaBusy || !scope.trashable}
    onclick={bulkActions.trash}
  />
</DisabledReason>
