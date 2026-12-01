<script lang="ts">
  import { lockedAria } from '#lib/actions/lockedAria.ts';
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { IconButton } from '@immich/ui';
  import { mdiTrashCanOutline } from '@mdi/js';

  const scope = bulkScope;
  const blocked = $derived(scope.blocked('trash'));
  const photos = $derived(
    scope.targetCount === 1 ? `this ${scope.noun}` : `selected ${scope.noun}s`
  );
  const title = $derived(hint(`Move ${photos} to the Immich trash`, 'trash'));
</script>

{#if layout.mode === 'touch'}
  <IconButton
    size="medium"
    variant="ghost"
    color="secondary"
    shape="round"
    class="size-11 shrink-0 {blocked ? 'opacity-50' : ''}"
    icon={mdiTrashCanOutline}
    {title}
    aria-label="Move to Immich trash"
    {@attach lockedAria(blocked)}
    disabled={bulkActions.metaBusy}
    onclick={bulkActions.trash}
  />
{:else}
  <DisabledReason locked={blocked} reason={scope.reason('trash')} class="flex shrink-0">
    <IconButton
      size="small"
      variant="ghost"
      color="secondary"
      icon={mdiTrashCanOutline}
      {title}
      aria-label="Move to Immich trash"
      disabled={bulkActions.metaBusy || blocked}
      onclick={bulkActions.trash}
    />
  </DisabledReason>
{/if}
