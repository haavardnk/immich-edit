<script lang="ts">
  import type { MapMarker } from '#lib/api/map.ts';
  import type { SavedPlace } from '#lib/api/places.ts';
  import { placeAt } from '#lib/browse/locationOps.ts';
  import { locationName } from '#lib/browse/locationCopy.ts';
  import { awayFrom, idsNear, locationOfSpot } from '#lib/geotag/spots.ts';
  import NameField from '#lib/components/NameField.svelte';
  import PlaceCaption from '#lib/components/map/PlaceCaption.svelte';
  import PlaceRadiusSlider from '#lib/components/map/PlaceRadiusSlider.svelte';
  import { PlaceCardAnchor } from '#lib/map/placeCardAnchor.svelte.ts';
  import { fitCircle } from '#lib/map/placeCircle.ts';
  import { places } from '#lib/stores/places.svelte.ts';
  import { locationClipboard } from '#lib/stores/locationClipboard.svelte.ts';
  import { selection } from '#lib/stores/selection.svelte.ts';
  import { toasts } from '#lib/stores/toasts.svelte.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import { Button, Icon, IconButton } from '@immich/ui';
  import {
    mdiArrowAll,
    mdiContentCopy,
    mdiDeleteOutline,
    mdiPencilOutline,
    mdiStar
  } from '@mdi/js';
  import type { Map as MapLibreMap } from 'maplibre-gl';

  let {
    place,
    map,
    markers,
    draft = $bindable(),
    onMove,
    onClose
  }: {
    place: SavedPlace;
    map: MapLibreMap | null;
    markers: readonly MapMarker[];
    draft: number | null;
    onMove: (place: SavedPlace) => void;
    onClose: () => void;
  } = $props();

  let renaming = $state(false);

  const anchor = new PlaceCardAnchor(
    () => place.lat,
    () => place.radius_m
  );
  const radius = $derived(draft ?? place.radius_m);
  const inside = $derived(idsNear(markers, place, radius).length);
  const movable = $derived(awayFrom(selection.selected, markers, place));

  $effect(() => {
    const target = map;
    if (!target) return;
    return anchor.follow(target, place);
  });

  $effect(() => {
    const key = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape' || renaming) return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
    };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  });

  function copy(): void {
    const location = locationOfSpot(place);
    locationClipboard.copy(location);
    toasts.push('success', `Copied ${place.name || locationName(location)}`);
    onClose();
  }

  async function rename(name: string): Promise<void> {
    const trimmed = name.trim();
    if (trimmed === place.name || (await places.rename(place, trimmed))) renaming = false;
  }

  function slide(next: number): void {
    anchor.hold();
    draft = next;
  }

  async function resize(next: number): Promise<void> {
    slide(next);
    const saved = await places.resize(place, next);
    if (saved && map) await fitCircle(map, { at: place, metres: next }, anchor.insets);
    if (draft !== next) return;
    draft = null;
    anchor.release();
  }

  function remove(): void {
    onClose();
    void places.remove(place);
  }

  function placeHere(): void {
    const ids = movable;
    const { lat, lon, place: name } = locationOfSpot(place);
    onClose();
    void placeAt(ids, lat, lon, name);
  }

  const focus = (card: HTMLElement): void => {
    (card.querySelector<HTMLElement>('[data-place-here]') ?? card).focus();
  };
</script>

{#snippet action(
  icon: string,
  label: string,
  run: () => void,
  color: 'secondary' | 'danger' = 'secondary'
)}
  <IconButton
    size="small"
    variant="ghost"
    {color}
    class="shrink-0 touch:size-11"
    {icon}
    title={label}
    aria-label={label}
    onclick={run}
  />
{/snippet}

{#if anchor.point}
  <div
    role="dialog"
    aria-label={place.name}
    tabindex="-1"
    class="absolute z-30 w-78 -translate-x-1/2 rounded-xl bg-light-100 p-3 shadow-popover ring-1 ring-hairline outline-none"
    class:-translate-y-full={anchor.above}
    style:left="{anchor.left}px"
    style:top="{anchor.top}px"
    bind:offsetHeight={anchor.height}
    data-place-card
    {@attach focus}
  >
    {#if renaming}
      <NameField
        initial={place.name}
        ariaLabel="Name of {place.name}"
        onsave={rename}
        oncancel={() => (renaming = false)}
      />
    {:else}
      <div class="flex items-center gap-1">
        <Icon icon={mdiStar} size="16px" class="me-1 shrink-0 text-primary" aria-hidden />
        <p class="min-w-0 flex-1 truncate text-sm font-semibold text-light-950">{place.name}</p>
        <IconButton
          size="small"
          variant="ghost"
          color="secondary"
          class="shrink-0 touch:size-11"
          icon={mdiPencilOutline}
          title="Rename"
          aria-label="Rename {place.name}"
          onclick={() => (renaming = true)}
        />
        {@render action(mdiContentCopy, 'Copy location', copy)}
        {@render action(mdiArrowAll, 'Move', () => onMove(place))}
        {@render action(mdiDeleteOutline, 'Remove', remove, 'danger')}
      </div>
    {/if}
    <PlaceCaption count={inside} spot={place} />
    <div class="mt-3">
      <PlaceRadiusSlider
        {radius}
        name={place.name}
        oninput={slide}
        onchange={(next) => void resize(next)}
      />
    </div>
    {#if movable.length > 0}
      <Button size="small" class="mt-3 w-full touch:h-11" onclick={placeHere} data-place-here>
        Place {countOf(movable.length, 'selected photo')} here
      </Button>
    {/if}
  </div>
{/if}
