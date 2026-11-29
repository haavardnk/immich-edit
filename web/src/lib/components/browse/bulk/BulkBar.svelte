<script lang="ts">
  import BulkCullPill from '#lib/components/browse/bulk/BulkCullPill.svelte';
  import TouchCullBar from '#lib/components/browse/bulk/TouchCullBar.svelte';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { layout } from '#lib/device/layout.svelte.ts';

  let { placement }: { placement: 'float' | 'dock' } = $props();

  const docked = $derived(layout.mode === 'touch');
</script>

{#if placement === 'dock'}
  {#if docked && bulkScope.selecting}
    <TouchCullBar />
  {/if}
{:else if !docked && bulkScope.selecting}
  <BulkCullPill />
{/if}
