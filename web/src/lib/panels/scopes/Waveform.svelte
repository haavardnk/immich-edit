<script lang="ts">
  import ScopeCanvas from './ScopeCanvas.svelte';
  import { rasterize } from './rasterize';
  import { waveformLayout } from './waveformBand';
  import type { ScopeGrid } from '#lib/types/preview.ts';
  import { appear } from '#lib/motion/reveal.ts';

  let {
    grid,
    gain,
    parade,
    label,
    height,
    mini = false
  }: {
    grid: ScopeGrid;
    gain: number;
    parade: boolean;
    label: string;
    height: number;
    mini?: boolean;
  } = $props();

  const raster = $derived(rasterize(grid, gain, parade));
  const layout = $derived(waveformLayout(grid));
  const levels = [0, 25, 50, 75, 100];
  const moves = 'transition-[top,transform] duration-base ease-standard';

  function labelShift(top: number): number {
    if (top <= 0) return 0;
    return top >= 100 ? -100 : -50;
  }
</script>

<div
  class="relative w-full {mini ? '' : 'bg-plot-surface'}"
  style:height="{height}px"
  role="img"
  aria-label={label}
>
  <ScopeCanvas {raster} />
  <svg
    viewBox="0 0 100 100"
    preserveAspectRatio="none"
    aria-hidden="true"
    class="pointer-events-none absolute inset-0 h-full w-full"
  >
    {#if layout.band}
      <g data-testid="waveform-hdr-band" transition:appear>
        {#each layout.tints as tint (tint.color)}
          <rect
            x="0"
            width="100"
            y={tint.top}
            height={tint.height}
            fill="color-mix(in srgb, {tint.color} 12%, transparent)"
          />
        {/each}
        {#each layout.stops as stop (stop.label)}
          <line
            x1="0"
            x2="100"
            y1={stop.top}
            y2={stop.top}
            stroke="var(--color-plot-line)"
            stroke-opacity="0.14"
            stroke-width="0.4"
          />
        {/each}
      </g>
    {/if}
    <g class={moves} style:transform="translateY({layout.band}px) scaleY({1 - layout.band / 100})">
      {#each levels as level (level)}
        <line
          x1="0"
          x2="100"
          y1={100 - level}
          y2={100 - level}
          stroke="var(--color-plot-line)"
          stroke-opacity={level === 100 && layout.band ? 0.4 : 0.14}
          stroke-width="0.4"
        />
      {/each}
    </g>
    {#if parade}
      <line
        x1="33.33"
        x2="33.33"
        y1="0"
        y2="100"
        stroke="var(--color-plot-line)"
        stroke-opacity="0.2"
        stroke-width="0.4"
      />
      <line
        x1="66.66"
        x2="66.66"
        y1="0"
        y2="100"
        stroke="var(--color-plot-line)"
        stroke-opacity="0.2"
        stroke-width="0.4"
      />
    {/if}
  </svg>
  {#if !mini}
    {#each layout.levels as level (level.label)}
      <span
        class="pointer-events-none absolute left-0.5 font-mono text-nano text-plot-ink/45 {moves}"
        style:top="{level.top}%"
        style:transform="translateY({labelShift(level.top)}%)"
      >
        {level.label}
      </span>
    {/each}
    {#each layout.stops as stop (stop.label)}
      <span
        class="pointer-events-none absolute left-0.5 font-mono text-nano text-plot-ink/45"
        style:top="{stop.top}%"
        transition:appear
      >
        {stop.label}
      </span>
    {/each}
  {/if}
</div>
