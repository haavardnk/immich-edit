<script lang="ts">
  import { trackFraction, type DateScrub } from '#lib/browse/dateScrub.svelte.ts';
  import { railMarks } from '#lib/browse/scrubberModel.ts';
  import { scrubLabel } from '#lib/browse/scrubDays.ts';
  import { shownNoun } from '#lib/browse/mediaFilter.ts';
  import { browseControls } from '#lib/stores/browseControls.svelte.ts';
  import { pointerDrag } from '#lib/gestures/drag.ts';
  import { observeSize } from '#lib/actions/observeSize.ts';

  let { scrub }: { scrub: DateScrub } = $props();

  const TOP = 26;
  const BOTTOM = 12;

  let track: HTMLDivElement | undefined = $state();
  let height = $state(0);

  const marks = $derived(railMarks(scrub.model, height, 24, 10));
  const hovered = $derived(scrub.month(scrub.preview));
  const label = $derived(scrubLabel(scrub.previewDay, hovered, shownNoun(browseControls.filters)));

  function measure(): void {
    height = track?.clientHeight ?? 0;
  }

  const fraction = (e: PointerEvent): number => trackFraction(track, e);

  const drag = pointerDrag({
    start: (e) => {
      if (e.button !== 0) return null;
      scrub.begin(fraction(e), e.pointerType);
      return {};
    },
    move: (e) => scrub.drag(fraction(e), e.pointerType),
    end: () => scrub.end(true),
    cancel: () => scrub.cancel(),
    hover: (e) => scrub.hover(fraction(e))
  });
</script>

<div
  {...scrub.slider}
  data-testid="date-rail"
  class="relative z-10 flex-1 cursor-pointer touch-none select-none outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-primary"
  {...drag.on()}
  onpointerleave={() => scrub.leave()}
>
  <div
    bind:this={track}
    use:observeSize={measure}
    class="absolute inset-x-0"
    style:top="{TOP}px"
    style:bottom="{BOTTOM}px"
    data-testid="date-rail-track"
    aria-hidden="true"
  >
    {#each marks.years as year (year.label)}
      <span
        class="absolute right-2.5 -translate-y-full pb-1 text-caption leading-none font-semibold text-dark/65 tabular-nums"
        style:top="{year.at * 100}%"
      >
        {year.label}
      </span>
    {/each}
    {#each marks.dots as at (at)}
      <span
        class="absolute right-3.5 -mt-0.5 size-1.25 rounded-full bg-light-300"
        style:top="{at * 100}%"
      ></span>
    {/each}
    {#if scrub.markAt !== null}
      <span
        data-testid="date-rail-mark"
        class="absolute right-1.5 h-0.75 w-6.5 -translate-y-1/2 rounded-full bg-primary"
        style:top="{scrub.markAt * 100}%"
      ></span>
    {/if}
    {#if scrub.previewAt !== null && label}
      <span
        class="absolute right-0 h-0.5 w-13 -translate-y-1/2 bg-light-950"
        style:top="{scrub.previewAt * 100}%"
      ></span>
      <span
        data-testid="date-rail-bubble"
        class="pointer-events-none absolute right-14.5 -translate-y-1/2 rounded-lg bg-light-50 px-3 py-1.5 text-label font-medium whitespace-nowrap text-light-950 shadow-popover ring-1 ring-hairline"
        style:top="{scrub.previewAt * 100}%"
      >
        {label.title}{#if label.count}<small class="ms-1.5 text-xs font-normal text-dark/65">
            {label.count}
          </small>{/if}
      </span>
    {/if}
  </div>
</div>
