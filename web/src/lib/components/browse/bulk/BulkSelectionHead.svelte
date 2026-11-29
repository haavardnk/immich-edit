<script lang="ts">
  import TruncationTooltip from '#lib/components/TruncationTooltip.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { ROOMY_TEXT } from '#lib/browse/bulk/bulkBarFit.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { Button, IconButton } from '@immich/ui';
  import { mdiClose } from '@mdi/js';
  import { mergeProps } from 'bits-ui';

  const scope = bulkScope;
  const actions = bulkActions;
</script>

<div class="flex min-w-0 items-center gap-2">
  <IconButton
    size="small"
    variant="ghost"
    color="secondary"
    class="shrink-0"
    icon={mdiClose}
    title={hint(scope.closeLabel, 'gridClearSelection')}
    aria-label={scope.closeLabel}
    onclick={actions.clear}
  />
  <div class="flex min-w-0 items-baseline gap-2" aria-live="polite">
    {#if scope.single}
      <span class="sr-only">1 selected</span>
      <TruncationTooltip text={scope.single.originalFileName}>
        {#snippet child({ props })}
          <span
            {...mergeProps(props, { tabindex: -1 })}
            data-truncate
            aria-hidden="true"
            class="block max-w-80 truncate text-sm font-semibold"
          >
            {scope.single?.originalFileName}
          </span>
        {/snippet}
      </TruncationTooltip>
    {:else}
      <span class="shrink-0 text-sm font-semibold whitespace-nowrap">
        {scope.targetCount} selected
      </span>
      {#if scope.scope}
        <span class="{ROOMY_TEXT} shrink-0 text-sm whitespace-nowrap text-dark/65">
          {scope.scope}
        </span>
      {/if}
    {/if}
  </div>
  {#if scope.canSelectAll}
    <Button
      size="small"
      variant="ghost"
      color="primary"
      class="shrink-0 px-2"
      title={hint('Load and select all photos', 'gridSelectAll')}
      loading={scope.selectingAll}
      disabled={actions.busy || scope.loadingMore}
      onclick={() => void actions.selectAll()}
    >
      Select all
    </Button>
  {/if}
</div>
