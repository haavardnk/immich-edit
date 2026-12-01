<script lang="ts">
  import PlaceRow from '#lib/components/map/PlaceRow.svelte';
  import type { PlaceSection, PlaceSuggestion } from '#lib/geotag/placeSuggestions.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import type { Snippet } from 'svelte';

  let {
    sections,
    onPick,
    onExit,
    row,
    class: className = ''
  }: {
    sections: readonly PlaceSection[];
    onPick: (suggestion: PlaceSuggestion) => void;
    onExit?: () => void;
    row?: Snippet<[PlaceSuggestion]>;
    class?: string;
  } = $props();

  let element = $state<HTMLElement | null>(null);

  export function focusFirst(): void {
    element?.querySelector<HTMLElement>('[data-place-row]')?.focus();
  }

  function hold(event: MouseEvent): void {
    if (!(event.target instanceof HTMLInputElement)) event.preventDefault();
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    const rows = [...(element?.querySelectorAll<HTMLElement>('[data-place-row]') ?? [])];
    const at = event.target instanceof HTMLElement ? rows.indexOf(event.target) : -1;
    if (at < 0) return;
    event.preventDefault();
    const next = at + (event.key === 'ArrowDown' ? 1 : -1);
    if (next < 0) onExit?.();
    else rows[Math.min(next, rows.length - 1)]?.focus();
  }
</script>

<div
  bind:this={element}
  class="max-h-80 overflow-y-auto rounded-lg border border-hairline bg-light-100 py-1 shadow-popover touch:max-h-[45vh] {className}"
  onkeydown={keydown}
  onmousedown={hold}
  role="presentation"
  data-place-results
  transition:reveal
>
  {#each sections as section (section.id)}
    {#if section.items.length > 0}
      <ul aria-label={section.title}>
        {#if section.heading}
          <li class="px-3 pt-2 pb-1 touch:px-4">
            <span class="section-label text-dark/65">{section.heading}</span>
          </li>
        {/if}
        {#each section.items as suggestion (suggestion.key)}
          <li class="flex items-center pe-1">
            {#if row}
              {@render row(suggestion)}
            {:else}
              <PlaceRow {suggestion} onclick={onPick} />
            {/if}
          </li>
        {/each}
        {#if section.id === 'found'}
          <li class="border-t border-hairline px-3 pt-1.5 pb-0.5 text-micro text-dark/65">
            Search by Photon · OpenStreetMap
          </li>
        {/if}
      </ul>
    {/if}
  {/each}
</div>
