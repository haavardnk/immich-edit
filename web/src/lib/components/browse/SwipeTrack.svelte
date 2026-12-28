<script lang="ts">
  import { LoupeStage, type LoupeStageSpec } from '#lib/browse/loupeStage.ts';
  import { SWIPE_GAP, type StepDelta } from '#lib/browse/loupeSwipe.ts';
  import { onDestroy, type Snippet } from 'svelte';
  import { prefersReducedMotion } from 'svelte/motion';

  let {
    neighbours,
    scrim,
    canStep,
    current,
    step,
    dismiss,
    openInfo,
    children
  }: {
    neighbours: readonly { side: StepDelta; src: string | null }[];
    scrim?: () => HTMLElement | null;
    openInfo?: () => void;
    children: Snippet<[LoupeStage]>;
  } & Pick<LoupeStageSpec, 'canStep' | 'current' | 'step' | 'dismiss'> = $props();

  let track = $state<HTMLDivElement | null>(null);

  const stage = new LoupeStage({
    track: () => track,
    scrim: () => scrim?.() ?? null,
    canStep: (delta) => canStep(delta),
    hasNeighbour: (delta) => neighbours.some(({ side }) => side === delta),
    current: () => current(),
    step: (delta) => step(delta),
    dismiss: () => dismiss(),
    openInfo: () => openInfo?.(),
    reducedMotion: () => prefersReducedMotion.current
  });

  onDestroy(() => stage.dispose());
</script>

<div class="relative flex min-h-0 min-w-0 flex-1 overflow-hidden">
  <div bind:this={track} data-testid="loupe-track" class="relative flex min-h-0 min-w-0 flex-1">
    {#each neighbours as { side, src } (side)}
      {#if src}
        <img
          {src}
          alt=""
          aria-hidden="true"
          draggable="false"
          data-testid="loupe-neighbour"
          class="pointer-events-none absolute inset-0 h-full w-full object-contain select-none"
          style="translate: calc({side} * (100% + {SWIPE_GAP}px)) 0"
        />
      {/if}
    {/each}
    {@render children(stage)}
  </div>
</div>
