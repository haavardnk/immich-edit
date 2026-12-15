<script lang="ts">
  import type { HdrHistogram, Histogram } from '#lib/types/preview.ts';
  import ElementTooltip from '#lib/components/ElementTooltip.svelte';
  import { HDR_RANGE_LIMIT, reachesLimit, SDR_SHARE } from '#lib/editor/hdrRange.ts';
  import { mergeProps } from 'bits-ui';
  import HistogramHdrZone from './HistogramHdrZone.svelte';
  import HistogramZones from './HistogramZones.svelte';

  let {
    hist,
    linear,
    hdr = null,
    gain,
    height,
    mini = false
  }: {
    hist: Histogram;
    linear: Histogram | null;
    hdr?: HdrHistogram | null;
    gain: number;
    height: number;
    mini?: boolean;
  } = $props();

  const W = 256;
  const H = 100;
  const levels = [0, 25, 50, 75, 100];

  function path(values: number[], gain: number): string {
    if (values.length === 0) return '';
    const max = Math.max(...values, 1);
    const n = values.length;
    let d = `M 0 ${H}`;
    for (let i = 0; i < n; i++) {
      const x = (i / (n - 1)) * W;
      const y = H - Math.min(1, ((values[i] ?? 0) / max) * gain) * H;
      d += ` L ${x.toFixed(1)} ${y.toFixed(1)}`;
    }
    d += ` L ${W} ${H} Z`;
    return d;
  }

  function clippingPct(h: Histogram, bin: number): number {
    const total = h.l.reduce((a, b) => a + b, 0);
    if (total === 0) return 0;
    return (((h.r[bin] ?? 0) + (h.g[bin] ?? 0) + (h.b[bin] ?? 0)) / (total * 3)) * 100;
  }

  const shadowClip = $derived(linear ? clippingPct(linear, 0) : 0);
  const highlightClip = $derived(linear && !hdr ? clippingPct(linear, 255) : 0);
  const atLimit = $derived(
    hdr !== null &&
      reachesLimit(
        hdr,
        hist.l.reduce((a, b) => a + b, 0)
      )
  );
</script>

<div
  class="relative flex w-full {mini ? '' : 'bg-plot-surface'}"
  style:height="{height}px"
  role="img"
  aria-label="Histogram"
>
  <div class="relative h-full" style:width="{hdr ? SDR_SHARE * 100 : 100}%">
    <svg
      viewBox="0 0 {W} {H}"
      preserveAspectRatio="none"
      aria-hidden="true"
      class="absolute inset-0 h-full w-full"
    >
      <path
        d={path(hist.r, gain)}
        fill="color-mix(in srgb, var(--color-channel-red) 45%, transparent)"
      />
      <path
        d={path(hist.g, gain)}
        fill="color-mix(in srgb, var(--color-channel-green) 45%, transparent)"
      />
      <path
        d={path(hist.b, gain)}
        fill="color-mix(in srgb, var(--color-channel-blue) 45%, transparent)"
      />
      <path
        d={path(hist.l, gain)}
        fill="none"
        stroke="color-mix(in srgb, var(--color-channel-luma) 60%, transparent)"
        stroke-width="1"
        vector-effect="non-scaling-stroke"
      />
    </svg>
    {#if !mini}
      <svg
        viewBox="0 0 100 100"
        preserveAspectRatio="none"
        aria-hidden="true"
        class="pointer-events-none absolute inset-0 h-full w-full"
      >
        {#each levels as level (level)}
          <line
            x1={level}
            x2={level}
            y1="0"
            y2="100"
            stroke="var(--color-plot-line)"
            stroke-opacity="0.14"
            stroke-width="0.4"
          />
        {/each}
      </svg>
      <div
        class="pointer-events-none absolute inset-x-0 bottom-0 flex justify-between px-0.5 text-nano font-mono text-plot-ink/45"
      >
        {#each levels as level (level)}
          <span>{level}</span>
        {/each}
      </div>
      <HistogramZones />
      {#if shadowClip > 0.1}
        <ElementTooltip text="Shadow clipping">
          {#snippet child({ props })}
            <div
              {...mergeProps(props, { tabindex: -1 })}
              class="absolute left-1 top-0.5 text-nano font-mono text-blue-400"
            >
              ▼
            </div>
          {/snippet}
        </ElementTooltip>
      {/if}
    {/if}
  </div>
  {#if hdr}
    <HistogramHdrZone {hdr} {gain} {mini} />
  {/if}
  {#if !mini}
    {#if atLimit}
      <ElementTooltip text="Pixels at the HDR limit">
        {#snippet child({ props })}
          <div
            {...mergeProps(props, { tabindex: -1 })}
            class="absolute right-1 top-0.5 font-mono text-nano"
            style:color={HDR_RANGE_LIMIT}
            data-testid="hdr-limit-indicator"
          >
            ▲
          </div>
        {/snippet}
      </ElementTooltip>
    {/if}
    {#if highlightClip > 0.1}
      <ElementTooltip text="Highlight clipping">
        {#snippet child({ props })}
          <div
            {...mergeProps(props, { tabindex: -1 })}
            class="absolute right-1 top-0.5 text-nano font-mono text-red-400"
          >
            ▲
          </div>
        {/snippet}
      </ElementTooltip>
    {/if}
  {/if}
</div>
