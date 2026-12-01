<script lang="ts">
  import type { PlaceSuggestion } from '#lib/geotag/placeSuggestions.ts';
  import { Icon } from '@immich/ui';

  let {
    suggestion,
    onclick
  }: { suggestion: PlaceSuggestion; onclick: (suggestion: PlaceSuggestion) => void } = $props();
</script>

<button
  type="button"
  class="flex min-w-0 flex-1 items-center gap-3 px-3 py-2 text-start outline-none hover:bg-subtle focus-visible:bg-subtle touch:px-4 touch:py-3"
  data-place-row
  onclick={() => onclick(suggestion)}
>
  <Icon
    icon={suggestion.icon}
    size="16px"
    class="shrink-0 {suggestion.saved ? 'text-primary' : 'text-dark/65'}"
    aria-hidden
  />
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="truncate text-sm text-light-950 touch:text-body">
      {suggestion.place.name}
    </span>
    {#if suggestion.place.detail}
      <span class="truncate text-caption text-dark/65 touch:text-sm">
        {suggestion.place.detail}
      </span>
    {/if}
  </span>
  {#if suggestion.trail}
    <span class="shrink-0 text-caption text-dark/65">{suggestion.trail}</span>
  {/if}
</button>
