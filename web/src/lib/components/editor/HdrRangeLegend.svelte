<script lang="ts">
  import { yieldsTo } from '#lib/editor/floatingScope.ts';
  import { rangeLegend } from '#lib/editor/hdrRange.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { appear } from '#lib/motion/reveal.ts';
  import { editor } from '#lib/stores/editor.svelte.ts';
  import { scopes } from '#lib/stores/scopes.svelte.ts';
  import { sliderDrag } from '#lib/stores/sliderDrag.svelte.ts';
  import { ui } from '#lib/stores/ui.svelte.ts';

  let { yieldToSliders = false }: { yieldToSliders?: boolean } = $props();

  const shown = $derived(
    ui.hdrRange &&
      editor.edits.hdr.enabled &&
      !editor.showingOriginal &&
      !editor.geometrySession &&
      editor.maskOverlayLayerId === null
  );
  const entries = $derived(rangeLegend(editor.edits.hdr.headroom_stops));
  const preferred = $derived(layout.phone && !layout.landscape ? 'tl' : 'bl');
  const corner = $derived(
    scopes.floating && scopes.corner === preferred ? (preferred === 'tl' ? 'bl' : 'tl') : preferred
  );
  const hidden = $derived(yieldToSliders && yieldsTo(sliderDrag.setting));
</script>

{#if shown}
  <div
    transition:appear
    data-testid="hdr-range-legend"
    data-corner={corner}
    class="pointer-events-none absolute left-3.5 z-10 flex h-6.5 items-center gap-2.5 rounded-full bg-black/60 px-2.5 text-caption whitespace-nowrap text-white/90 shadow-lg ring-1 ring-white/14 backdrop-blur-sm transition-opacity touch:h-8 touch:gap-3 touch:px-3 touch:text-sm {corner ===
    'tl'
      ? 'top-3.5 [[data-arrangement=side]_&]:top-15'
      : 'bottom-3.5'} {hidden ? 'opacity-0' : ''}"
  >
    {#each entries as entry (entry.label)}
      <span class="flex items-center gap-1">
        <span
          class="size-2.25 rounded-xs touch:size-2.75"
          style:background-color={entry.color}
          aria-hidden="true"
        ></span>
        {entry.label}
      </span>
    {/each}
  </div>
{/if}
