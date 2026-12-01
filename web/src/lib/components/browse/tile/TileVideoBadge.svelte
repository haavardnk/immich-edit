<script lang="ts">
  import { formatDuration } from '#lib/video/duration.ts';
  import { Icon } from '@immich/ui';
  import { mdiPlay } from '@mdi/js';

  let { duration }: { duration: number | null } = $props();

  const shown = $derived(duration === null ? null : formatDuration(duration));
</script>

<div
  role="img"
  aria-label={shown ? `Video, ${shown}` : 'Video'}
  class="flex h-5 shrink-0 items-center gap-0.5 rounded-full bg-black/55 pr-1.5 pl-1 text-micro font-medium tabular-nums"
>
  <Icon icon={mdiPlay} size="12px" aria-hidden="true" />
  {#if shown}
    <span>{shown}</span>
  {/if}
</div>
