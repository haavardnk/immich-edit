<script lang="ts">
  import { mapSearchHost } from '#lib/commands/map.ts';
  import TextInput from '#lib/components/TextInput.svelte';
  import type { PlaceSuggestion } from '#lib/geotag/placeSuggestions.ts';
  import { mapConfig } from '#lib/map/mapConfig.svelte.ts';
  import type { MapSearch } from '#lib/map/mapSearch.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { Icon, IconButton } from '@immich/ui';
  import { mdiClose, mdiMagnify } from '@mdi/js';
  import { flushSync } from 'svelte';

  let {
    search,
    cover,
    onDown,
    onPick
  }: {
    search: MapSearch;
    cover: boolean;
    onDown: () => void;
    onPick: (suggestion: PlaceSuggestion) => void;
  } = $props();

  let input = $state<HTMLInputElement | null>(null);
  let box = $state<HTMLElement | null>(null);

  const width = $derived(
    !search.open ? 'w-8 touch:w-11' : cover ? 'w-[calc(100cqw-2px)]' : 'w-75 touch:w-90'
  );

  export function start(): void {
    flushSync(() => search.begin());
    input?.focus();
  }

  export function focus(): void {
    input?.focus();
  }

  export function finish(): void {
    flushSync(() => search.close());
    box?.querySelector('button')?.focus();
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key === 'ArrowDown' && search.listed) {
      event.preventDefault();
      onDown();
    } else if (event.key === 'Enter') {
      event.preventDefault();
      const first = search.query.first;
      if (first) onPick(first);
    }
  }

  $effect(() => mapSearchHost.attach({ start }));
</script>

{#snippet magnifier(_disabled: boolean)}
  <Icon icon={mdiMagnify} size="60%" class="text-dark/65" aria-hidden />
{/snippet}

{#snippet clear(_disabled: boolean)}
  <IconButton
    size="tiny"
    shape="round"
    variant="ghost"
    color="secondary"
    class="me-1"
    icon={mdiClose}
    title="Close search"
    aria-label="Close search"
    onclick={finish}
  />
{/snippet}

<div
  bind:this={box}
  class="flex min-w-0 shrink items-center overflow-hidden motion-safe:transition-[width] motion-safe:duration-base motion-safe:ease-out {width}"
  data-map-search
>
  {#if search.open}
    <TextInput
      bind:ref={input}
      value={search.query.query}
      type="text"
      size="tiny"
      color="neutral"
      autocomplete="off"
      enterkeyhint="search"
      placeholder={mapConfig.search ? 'Search places or addresses' : 'Paste coordinates or a link'}
      aria-label="Search places"
      leadingIcon={magnifier}
      trailingIcon={clear}
      class="w-full ring-inset {cover
        ? 'rounded-xl'
        : 'rounded-s-xl rounded-e-none'} [&_input]:h-8 [&_input]:text-label touch:[&_input]:h-11 touch:[&_input]:text-body"
      oninput={(event: Event) => search.type((event.currentTarget as HTMLInputElement).value)}
      onkeydown={keydown}
    />
  {:else}
    <IconButton
      size="small"
      variant="ghost"
      shape="rectangle"
      color="secondary"
      class="shrink-0 touch:size-11"
      icon={mdiMagnify}
      title={hint('Search places', 'settingsSearch')}
      aria-label="Search places"
      onclick={start}
    />
  {/if}
</div>
