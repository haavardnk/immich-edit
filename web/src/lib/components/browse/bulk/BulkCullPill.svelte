<script lang="ts">
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { PILL, PILL_FOLD } from '#lib/browse/bulk/bulkBarFit.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { deselectLabel } from '#lib/browse/capabilities.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { shift } from '#lib/motion/shift.ts';
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import BulkDivider from '#lib/components/browse/bulk/BulkDivider.svelte';
  import BulkCullControls from '#lib/components/browse/bulk/BulkCullControls.svelte';
  import { Button } from '@immich/ui';

  const scope = bulkScope;
</script>

{#if scope.selecting}
  <div
    class="pointer-events-none absolute inset-x-0 bottom-[calc(1rem+var(--chrome-inset,0px))] z-40 flex justify-center px-4 {PILL}"
    transition:shift={{ y: 16 }}
  >
    <div
      role="toolbar"
      aria-label="Culling"
      class="pointer-events-auto flex max-w-full items-center rounded-2xl bg-light-100 px-2 py-1.5 shadow-2xl ring-1 ring-hairline"
    >
      <DisabledReason
        locked={scope.blocked('metadata')}
        reason={scope.reason('metadata')}
        class="flex min-w-0 items-center"
      >
        <BulkCullControls
          stars={PILL_FOLD}
          labels={PILL_FOLD}
          locked={bulkActions.metaBusy || scope.blocked('metadata')}
        />
      </DisabledReason>
      {#if scope.deselectable.length > 0}
        <div class="flex shrink-0 items-center" transition:reveal={{ axis: 'x' }}>
          <BulkDivider />
        </div>
      {/if}
      {#each scope.deselectable as cause (cause)}
        <div class="flex shrink-0 items-center" transition:reveal={{ axis: 'x' }}>
          <Button
            size="small"
            variant="ghost"
            color="primary"
            class="shrink-0"
            onclick={() => bulkActions.deselect(cause)}
          >
            {deselectLabel(cause)}
          </Button>
        </div>
      {/each}
    </div>
  </div>
{/if}
