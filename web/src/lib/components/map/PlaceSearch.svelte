<script lang="ts">
  import type { Place } from '#lib/api/map.ts';
  import type { SavedPlace } from '#lib/api/places.ts';
  import type { GeoLocation } from '#lib/browse/locationOps.ts';
  import ActionMenu from '#lib/components/ActionMenu.svelte';
  import MoreActionsButton from '#lib/components/MoreActionsButton.svelte';
  import NameField from '#lib/components/NameField.svelte';
  import SearchField from '#lib/components/SearchField.svelte';
  import PlaceResults from '#lib/components/map/PlaceResults.svelte';
  import PlaceRow from '#lib/components/map/PlaceRow.svelte';
  import SavedPlacesMenu from '#lib/components/map/SavedPlacesMenu.svelte';
  import {
    pickerPlaceActions,
    pickerPlaceMenu,
    type PickerPlaceAction
  } from '#lib/geotag/placeMenu.ts';
  import { PlaceQuery } from '#lib/geotag/placeQuery.svelte.ts';
  import type { PlaceSuggestion } from '#lib/geotag/placeSuggestions.ts';
  import { sameSpot } from '#lib/geotag/spots.ts';
  import { places } from '#lib/stores/places.svelte.ts';
  import { onMount } from 'svelte';

  let {
    onPick,
    pin = null,
    photon
  }: { onPick: (place: Place) => void; pin?: GeoLocation | null; photon: boolean } = $props();

  const search = new PlaceQuery(() => photon);
  let focused = $state(false);
  let box = $state<HTMLElement | null>(null);
  let field = $state<HTMLInputElement | null>(null);
  let list = $state<ReturnType<typeof PlaceResults> | null>(null);
  let renaming = $state<string | null>(null);

  const shown = $derived(
    !search.picked &&
      search.typed &&
      (focused || search.results.length > 0) &&
      search.first !== null
  );

  function pick(suggestion: PlaceSuggestion): void {
    onPick(suggestion.place);
    search.pick(suggestion);
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key === 'ArrowDown' && shown) {
      event.preventDefault();
      list?.focusFirst();
      return;
    }
    if (event.key !== 'Enter') return;
    event.preventDefault();
    if (search.first) pick(search.first);
  }

  function focusOut(event: FocusEvent): void {
    const next = event.relatedTarget;
    const inMenu = next instanceof Element && next.closest('[data-popover-content]') !== null;
    if (!inMenu && (!(next instanceof Node) || !box?.contains(next))) focused = false;
  }

  function run(action: PickerPlaceAction, place: SavedPlace): void {
    if (action === 'pin' && pin) void places.move(place, pin);
    else if (action === 'rename') renaming = place.id;
    else if (action === 'remove') void places.remove(place);
  }

  async function rename(place: SavedPlace, name: string): Promise<void> {
    const trimmed = name.trim();
    if (trimmed === place.name || (await places.rename(place, trimmed))) renaming = null;
  }

  onMount(() => {
    void places.ensure();
  });

  $effect(() => () => search.dispose());
</script>

{#snippet row(suggestion: PlaceSuggestion)}
  {@const saved = search.savedOf(suggestion)}
  {#if saved && renaming === saved.id}
    <div class="flex min-w-0 flex-1 items-center px-3 py-1.5 touch:px-4">
      <NameField
        initial={saved.name}
        ariaLabel="Name of {saved.name}"
        onsave={(name) => rename(saved, name)}
        oncancel={() => (renaming = null)}
      />
    </div>
  {:else}
    <PlaceRow {suggestion} onclick={pick} />
    {#if saved}
      <MoreActionsButton label="Actions for {saved.name}" title={saved.name} size="tiny">
        {#snippet children(close)}
          <ActionMenu
            groups={pickerPlaceMenu(pin !== null && !sameSpot(saved, pin))}
            actions={pickerPlaceActions(saved.name)}
            variant="popover"
            onrun={(action) => {
              close();
              run(action, saved);
            }}
          />
        {/snippet}
      </MoreActionsButton>
    {/if}
  {/if}
{/snippet}

<div bind:this={box} class="relative z-10" onfocusin={() => (focused = true)} onfocusout={focusOut}>
  <div class="flex items-center gap-2">
    <div class="min-w-0 flex-1">
      <SearchField
        bind:value={search.query}
        bind:ref={field}
        label="Search for a place"
        placeholder={photon
          ? 'Search places or addresses, or paste coordinates or a map link'
          : 'Paste coordinates or a map link'}
        oninput={search.search}
        onkeydown={keydown}
      />
    </div>
    <SavedPlacesMenu onPick={pick} />
  </div>
  {#if shown}
    <PlaceResults
      bind:this={list}
      sections={search.sections}
      onPick={pick}
      onExit={() => field?.focus()}
      {row}
      class="absolute inset-x-0 top-full mt-1"
    />
  {:else if search.status && !search.picked}
    <p class="mt-1 text-caption text-dark/65" role="status">{search.status}</p>
  {/if}
</div>
