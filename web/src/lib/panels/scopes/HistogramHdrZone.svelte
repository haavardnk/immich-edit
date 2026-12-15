<script lang="ts">
  import type { HdrHistogram } from '#lib/types/preview.ts';
  import { HDR_RANGE_BANDS, stopTicks } from '#lib/editor/hdrRange.ts';

  let { hdr, gain, mini = false }: { hdr: HdrHistogram; gain: number; mini?: boolean } = $props();

  const W = 100;
  const H = 100;

  const columns = $derived(
    Array.from({ length: Math.ceil(hdr.headroom_stops) }, (_, i) => ({
      x: (i / hdr.headroom_stops) * W,
      width: (Math.min(1, hdr.headroom_stops - i) / hdr.headroom_stops) * W,
      color: HDR_RANGE_BANDS[Math.min(i, HDR_RANGE_BANDS.length - 1)]
    }))
  );
  const ticks = $derived(stopTicks(hdr.headroom_stops));
  const area = $derived.by(() => {
    const n = hdr.bins.length;
    const max = Math.max(...hdr.bins, 1);
    let d = `M 0 ${H}`;
    for (let i = 0; i < n; i++) {
      const x = ((i + 0.5) / n) * W;
      const y = H - Math.min(1, ((hdr.bins[i] ?? 0) / max) * gain) * H;
      d += ` L ${x.toFixed(2)} ${y.toFixed(1)}`;
    }
    return `${d} L ${W} ${H} Z`;
  });
</script>

<div class="relative h-full flex-1" data-testid="histogram-hdr-zone">
  <svg
    viewBox="0 0 {W} {H}"
    preserveAspectRatio="none"
    aria-hidden="true"
    class="absolute inset-0 h-full w-full"
  >
    {#each columns as column (column.x)}
      <rect
        x={column.x}
        y="0"
        width={column.width}
        height={H}
        fill="color-mix(in srgb, {column.color} 12%, transparent)"
      />
      <line
        x1={column.x}
        x2={column.x}
        y1="0"
        y2={H}
        stroke="var(--color-plot-line)"
        stroke-opacity={column.x === 0 ? 0.4 : 0.14}
        stroke-width="1"
        vector-effect="non-scaling-stroke"
      />
    {/each}
    <path d={area} fill="color-mix(in srgb, var(--color-channel-luma) 40%, transparent)" />
  </svg>
  {#if !mini}
    {#each ticks as tick (tick)}
      <span
        class="pointer-events-none absolute bottom-0 font-mono text-nano text-plot-ink/45 {tick ===
        ticks.length
          ? '-translate-x-full'
          : '-translate-x-1/2'}"
        style:left="{(tick / hdr.headroom_stops) * 100}%"
      >
        +{tick}
      </span>
    {/each}
  {/if}
</div>
