<script lang="ts">
  import AttentionDot from '#lib/components/jobs/AttentionDot.svelte';
  import { jobs } from '#lib/stores/jobs.svelte.ts';
  import { IconButton } from '@immich/ui';
  import { mdiFormatListChecks } from '@mdi/js';

  let { size = 'medium' }: { size?: 'small' | 'medium' } = $props();
</script>

<div class="relative shrink-0">
  <IconButton
    {size}
    variant="ghost"
    color="secondary"
    shape="rectangle"
    class={jobs.open ? 'bg-light-200' : ''}
    icon={mdiFormatListChecks}
    title={jobs.attention ? 'Jobs: a job finished with failures' : 'Jobs'}
    aria-label="Jobs"
    aria-expanded={jobs.open}
    aria-controls={jobs.open ? 'jobs-panel' : undefined}
    onclick={jobs.toggle}
  />
  {#if jobs.activeCount > 0}
    <span
      class="pointer-events-none absolute -right-1 -top-1 min-w-4 rounded-full bg-primary px-1 text-center text-micro leading-4 text-light"
    >
      {jobs.activeCount}
    </span>
  {:else if jobs.attention}
    <AttentionDot class="absolute -right-0.5 -top-0.5" />
  {/if}
</div>
