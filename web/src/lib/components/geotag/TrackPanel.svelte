<script lang="ts">
  import TrackCameraShifts from '#lib/components/geotag/TrackCameraShifts.svelte';
  import TrackSection from '#lib/components/geotag/TrackSection.svelte';
  import TrackFooter from '#lib/components/geotag/TrackFooter.svelte';
  import TrackPhotoList from '#lib/components/geotag/TrackPhotoList.svelte';
  import TrackSources from '#lib/components/geotag/TrackSources.svelte';
  import { trackSession } from '#lib/stores/trackSession.svelte.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { IconButton } from '@immich/ui';
  import { mdiClose } from '@mdi/js';

  let { header = true, footer = true }: { header?: boolean; footer?: boolean } = $props();

  const session = trackSession;

  const subtitle = $derived(
    session.selection ? countOf(session.photos.length, `selected ${session.noun}`) : ''
  );
</script>

<div class="flex h-full min-h-0 flex-col" data-track-panel>
  {#if header}
    <div class="flex h-13 shrink-0 items-center gap-2 border-b border-hairline ps-4 pe-2">
      <div class="min-w-0 flex-1 leading-tight">
        <h2 class="truncate text-sm font-semibold text-light-950">Geotag from track</h2>
        {#if subtitle}
          <p class="truncate text-caption text-dark/65">{subtitle}</p>
        {/if}
      </div>
      <IconButton
        size="small"
        variant="ghost"
        color="secondary"
        class="touch:size-11"
        icon={mdiClose}
        title="Close track"
        aria-label="Close track"
        onclick={session.close}
      />
    </div>
  {/if}
  {#if session.tracks.length > 0}
    <div class="flex min-h-0 flex-1 flex-col overflow-y-auto">
      <div class="shrink-0">
        <TrackSection />
        <TrackCameraShifts />
      </div>
      <TrackPhotoList />
    </div>
  {:else}
    <div class="min-h-0 flex-1 overflow-y-auto">
      <TrackSources />
    </div>
  {/if}
  {#if footer && session.tracks.length > 0}
    <TrackFooter />
  {/if}
</div>
