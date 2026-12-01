<script lang="ts">
  import RangeSlider from '#lib/components/editor/controls/RangeSlider.svelte';
  import {
    decadeFrom,
    DEFAULT_RADIUS_METRES,
    RADIUS_SCALE,
    RADIUS_STEPS,
    radiusAt,
    radiusIndex,
    radiusText
  } from '#lib/geotag/placeRadius.ts';

  let {
    radius,
    name,
    oninput,
    onchange
  }: {
    radius: number;
    name: string;
    oninput: (radius: number) => void;
    onchange: (radius: number) => void;
  } = $props();

  const LAST = RADIUS_STEPS.length - 1;
  const COARSE = 6;

  const index = $derived(radiusIndex(radius));

  function read(event: Event): number {
    return radiusAt((event.currentTarget as HTMLInputElement).valueAsNumber);
  }

  function pageKeys(event: KeyboardEvent): void {
    if (event.key !== 'PageUp' && event.key !== 'PageDown') return;
    event.preventDefault();
    const next = radiusAt(decadeFrom(index, event.key === 'PageUp' ? 1 : -1));
    if (next === radius) return;
    oninput(next);
    onchange(next);
  }
</script>

<div class="flex items-center gap-2.5 touch:gap-3" data-place-radius-slider>
  <span class="shrink-0 text-caption text-dark/80 select-none touch:text-body">Radius</span>
  <div class="relative min-w-0 flex-1 touch:pb-5">
    <RangeSlider
      class="slider-range-large"
      label="Radius of {name}"
      min={0}
      max={LAST}
      step={1}
      coarseStep={COARSE}
      defaultValue={radiusIndex(DEFAULT_RADIUS_METRES)}
      value={index}
      valueText={radiusText(radius)}
      oninput={(event) => oninput(read(event))}
      onchange={(event) => onchange(read(event))}
      onkeydown={pageKeys}
    />
    <div
      class="pointer-events-none absolute inset-x-0 bottom-0 hidden h-4 touch:block"
      aria-hidden="true"
    >
      {#each RADIUS_SCALE as mark (mark)}
        <span
          class="absolute -translate-x-1/2 text-caption whitespace-nowrap text-dark/65 tabular-nums"
          style:left="calc(14px + (100% - 28px) * {radiusIndex(mark) / LAST})"
        >
          {radiusText(mark)}
        </span>
      {/each}
    </div>
  </div>
  <span
    class="w-14 shrink-0 rounded bg-light-200 py-0.5 text-center font-mono text-micro text-dark tabular-nums touch:w-17 touch:py-1.5 touch:text-xs"
    data-place-radius-value
  >
    {radiusText(radius)}
  </span>
</div>
