<script lang="ts">
  import MapSearchField from '#lib/components/map/MapSearchField.svelte';
  import PlaceResults from '#lib/components/map/PlaceResults.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import type { PlaceSuggestion } from '#lib/geotag/placeSuggestions.ts';
  import { mapFullscreen } from '#lib/map/mapFullscreen.svelte.ts';
  import type { MapSearch } from '#lib/map/mapSearch.svelte.ts';
  import { collapseX } from '#lib/motion/collapse.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { shift } from '#lib/motion/shift.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { holdEscape } from '#lib/stores/overlays.ts';
  import { trackSession } from '#lib/stores/trackSession.svelte.ts';
  import { IconButton } from '@immich/ui';
  import {
    mdiFitToScreenOutline,
    mdiFullscreen,
    mdiFullscreenExit,
    mdiImageMultiple,
    mdiImageMultipleOutline,
    mdiStar,
    mdiStarOutline
  } from '@mdi/js';

  let {
    stars = $bindable(),
    photos = $bindable(),
    canFit,
    onFit,
    search,
    hidden = false
  }: {
    stars: boolean;
    photos: boolean;
    canFit: boolean;
    onFit: () => void;
    search: MapSearch;
    hidden?: boolean;
  } = $props();

  const BUTTON = {
    size: 'small',
    variant: 'ghost',
    shape: 'rectangle',
    class: 'touch:size-11'
  } as const;
  const full = $derived(mapFullscreen.on);
  const cover = $derived(layout.compact && !layout.landscape);
  const tucked = $derived(cover && search.open);

  let box = $state<HTMLElement | null>(null);
  let field = $state<ReturnType<typeof MapSearchField> | null>(null);
  let list = $state<ReturnType<typeof PlaceResults> | null>(null);

  function keydown(event: KeyboardEvent): void {
    if (event.key !== 'Escape' || !search.open) return;
    event.preventDefault();
    event.stopPropagation();
    if (search.listed) {
      search.quiet = true;
      field?.focus();
    } else field?.finish();
  }

  $effect(() => {
    if (search.open && search.focused) return holdEscape();
  });

  function inSearch(node: EventTarget | null): boolean {
    return (
      node instanceof Element &&
      box?.contains(node) === true &&
      node.closest('[data-map-search], [data-place-results]') !== null
    );
  }

  function focusIn(event: FocusEvent): void {
    if (inSearch(event.target)) search.focused = true;
  }

  function focusOut(): void {
    queueMicrotask(() => {
      if (inSearch(document.activeElement)) return;
      search.focused = false;
      if (!search.query.typed && !search.found) search.close();
    });
  }

  function pick(suggestion: PlaceSuggestion): void {
    search.pick(suggestion);
    const active = document.activeElement;
    if (active instanceof HTMLElement && box?.contains(active)) active.blur();
    search.focused = false;
  }
</script>

{#if !hidden}
  <div
    class="pointer-events-none absolute inset-x-3 top-3 z-10 flex flex-col items-end @container"
    transition:shift={{ y: -8 }}
  >
    <div
      bind:this={box}
      class="pointer-events-auto relative max-w-full"
      onfocusin={focusIn}
      onfocusout={focusOut}
      onkeydown={keydown}
      role="presentation"
    >
      <div
        class="flex max-w-full overflow-hidden rounded-xl border border-hairline bg-light-100 shadow-popover"
        role="group"
        aria-label="Map view"
        data-map-view-bar
      >
        <MapSearchField
          bind:this={field}
          {search}
          {cover}
          onDown={() => list?.focusFirst()}
          onPick={pick}
        />
        <div
          class="flex shrink-0 motion-safe:transition-opacity motion-safe:duration-base {tucked
            ? 'opacity-0'
            : ''}"
          inert={tucked}
          {@attach collapseX(tucked)}
        >
          {#if trackSession.active}
            <IconButton
              {...BUTTON}
              color={photos ? 'primary' : 'secondary'}
              icon={photos ? mdiImageMultiple : mdiImageMultipleOutline}
              title={photos ? 'Hide photos on the map' : 'Show photos on the map'}
              aria-label="Photos on the map"
              aria-pressed={photos}
              onclick={() => (photos = !photos)}
            />
          {/if}
          <IconButton
            {...BUTTON}
            color={stars ? 'primary' : 'secondary'}
            icon={stars ? mdiStar : mdiStarOutline}
            title={stars ? 'Hide saved places' : 'Show saved places'}
            aria-label="Saved places"
            aria-pressed={stars}
            onclick={() => (stars = !stars)}
          />
          <IconButton
            {...BUTTON}
            color="secondary"
            icon={mdiFitToScreenOutline}
            title="Fit all photos"
            aria-label="Fit all photos"
            disabled={!canFit}
            onclick={onFit}
          />
          {#if full}
            <IconButton
              {...BUTTON}
              color="secondary"
              icon={mdiFullscreenExit}
              title={hint('Exit fullscreen', 'mapExitFullscreen')}
              aria-label="Exit fullscreen"
              onclick={() => mapFullscreen.exit()}
            />
          {:else}
            <IconButton
              {...BUTTON}
              color="secondary"
              icon={mdiFullscreen}
              title={hint('Fullscreen', 'fullscreen')}
              aria-label="Fullscreen"
              onclick={() => mapFullscreen.enter()}
            />
          {/if}
        </div>
      </div>
      {#if search.listed}
        <PlaceResults
          bind:this={list}
          sections={search.query.sections}
          onPick={pick}
          onExit={() => field?.focus()}
          class="absolute top-full left-0 mt-1 max-w-full {cover ? 'w-full' : 'w-75 touch:w-90'}"
        />
      {:else if search.noted}
        <p
          class="absolute top-full left-0 mt-1 max-w-full rounded-lg border border-hairline bg-light-100 px-3 py-2 text-caption text-dark/65 shadow-popover {cover
            ? 'w-full'
            : 'w-75 touch:w-90'}"
          role="status"
          transition:reveal
        >
          {search.noted}
        </p>
      {/if}
    </div>
  </div>
{/if}
