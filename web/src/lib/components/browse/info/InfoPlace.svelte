<script lang="ts">
  import InfoSection from '#lib/components/browse/info/InfoSection.svelte';
  import InfoPlaceActions from '#lib/components/browse/info/InfoPlaceActions.svelte';
  import TruncationTooltip from '#lib/components/TruncationTooltip.svelte';
  import MiniMap from '#lib/components/map/MiniMap.svelte';
  import { placeOf } from '#lib/geotag/placeLabel.ts';
  import { allows } from '#lib/browse/capabilities.ts';
  import { places } from '#lib/stores/places.svelte.ts';
  import type { AssetSummary } from '#lib/types/album.ts';
  import { Icon } from '@immich/ui';
  import { mdiStar } from '@mdi/js';

  let { asset }: { asset: AssetSummary } = $props();

  const appear =
    'starting:opacity-0 motion-safe:transition-opacity motion-safe:duration-base motion-safe:ease-standard';

  const place = $derived(placeOf(asset.exifInfo, places.saved));
  const detail = $derived.by(() => {
    if (!place) return null;
    const parts = [place.region, place.coordinates === place.name ? null : place.coordinates];
    const text = parts.filter((part): part is string => part !== null).join(' · ');
    return text === '' ? null : text;
  });
</script>

{#if place || allows(asset, 'metadata')}
  <InfoSection title="Place">
    {#if place?.point}
      <div class="mb-2">
        <MiniMap point={place.point} label={place.name} photo={asset.id} saved={place.saved} />
      </div>
    {/if}
    {#if place}
      <div class="flex min-w-0 flex-col gap-0.5">
        <div
          data-place-label
          class="flex min-w-0 items-center gap-1 text-label text-light-950/90 touch:text-base"
        >
          {#if place.saved}
            <Icon
              icon={mdiStar}
              size="1em"
              class="shrink-0 text-primary {appear}"
              aria-hidden="true"
            />
            <span class="sr-only">Saved place</span>
          {/if}
          <TruncationTooltip text={place.name}>
            {#snippet child({ props })}
              <span {...props} class="truncate font-semibold">{place.name}</span>
            {/snippet}
          </TruncationTooltip>
          {#if place.distance}
            <span class="shrink-0 whitespace-pre text-light-950/65 {appear}">
              · {place.distance}
            </span>
          {/if}
        </div>
        {#if detail}
          <TruncationTooltip text={detail}>
            {#snippet child({ props })}
              <span {...props} class="truncate text-xs text-light-950/65 touch:text-sm">
                {detail}
              </span>
            {/snippet}
          </TruncationTooltip>
        {/if}
      </div>
    {:else}
      <p class="text-xs text-light-950/65 touch:text-sm">No location</p>
    {/if}
    <InfoPlaceActions {asset} />
  </InfoSection>
{/if}
