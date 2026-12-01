<script lang="ts">
  import type { MapMarker } from '#lib/api/map.ts';
  import type { SavedPlace } from '#lib/api/places.ts';
  import PlaceCaption from '#lib/components/map/PlaceCaption.svelte';
  import PlaceRadiusSlider from '#lib/components/map/PlaceRadiusSlider.svelte';
  import BackLayer from '#lib/components/shell/BackLayer.svelte';
  import BottomSheet from '#lib/components/sheet/BottomSheet.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { idsNear } from '#lib/geotag/spots.ts';
  import { fitCircle, type MapInsets } from '#lib/map/placeCircle.ts';
  import type { PlaceEditor } from '#lib/map/placeEditor.svelte.ts';
  import { shift } from '#lib/motion/shift.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiStar } from '@mdi/js';
  import type { Map as MapLibreMap } from 'maplibre-gl';
  import { untrack } from 'svelte';

  let {
    editor,
    map,
    markers,
    lift
  }: {
    editor: PlaceEditor;
    map: MapLibreMap | null;
    markers: readonly MapMarker[];
    lift: number;
  } = $props();

  const EDGE = 12;

  let shown = $state.raw<SavedPlace | null>(null);
  let panel = $state<HTMLElement | null>(null);

  const place = $derived(editor.resizing);
  const radius = $derived(editor.draft ?? shown?.radius_m ?? 0);
  const inside = $derived(shown ? idsNear(markers, shown, radius).length : 0);
  const sheet = $derived(!layout.landscape);
  const aside = $derived(layout.landscape && layout.phone);

  $effect.pre(() => {
    if (place) shown = place;
  });

  function insets(): MapInsets {
    const box = panel?.closest<HTMLElement>('[data-sheet-panel]') ?? panel;
    const height = box?.offsetHeight ?? 0;
    if (aside) return { top: 0, right: (box?.offsetWidth ?? 0) + EDGE, bottom: 0, left: 0 };
    return { top: 0, right: 0, bottom: height + (sheet ? 0 : EDGE), left: 0 };
  }

  function fit(always: boolean): void {
    if (map && shown) void fitCircle(map, { at: shown, metres: radius }, insets(), always);
  }

  $effect(() => {
    if (!panel || !place) return;
    untrack(() => fit(true));
  });
</script>

{#snippet title()}
  <div class="flex min-w-0 flex-1 items-start gap-3">
    <Icon icon={mdiStar} size="20px" class="mt-0.5 shrink-0 text-primary" aria-hidden />
    <div class="min-w-0">
      <p class="truncate text-base font-semibold text-light-950">{shown?.name}</p>
      {#if shown}
        <PlaceCaption count={inside} spot={shown} />
      {/if}
    </div>
  </div>
{/snippet}

{#snippet slider()}
  {#if shown}
    <PlaceRadiusSlider
      {radius}
      name={shown.name}
      oninput={(next) => (editor.draft = next)}
      onchange={() => fit(false)}
    />
  {/if}
{/snippet}

{#snippet buttons(large: boolean)}
  <Button
    size={large ? 'large' : 'medium'}
    variant="ghost"
    color="secondary"
    class={large ? 'flex-1' : 'h-11'}
    onclick={() => editor.cancelResize()}
  >
    Cancel
  </Button>
  <Button
    size={large ? 'large' : 'medium'}
    class={large ? 'flex-1' : 'h-11'}
    loading={editor.busy}
    onclick={() => void editor.finishResize()}
  >
    Done
  </Button>
{/snippet}

{#if place}
  <BackLayer onBack={() => editor.cancelResize()} />
{/if}

{#if sheet}
  <BottomSheet
    open={place !== null}
    onOpenChange={(open) => {
      if (!open) editor.cancelResize();
    }}
    onExited={() => {
      if (!editor.resizing) shown = null;
    }}
    modal={false}
    title="Radius of {shown?.name ?? ''}"
    titleHidden
    {lift}
    data-place-radius
  >
    <div class="flex flex-col gap-4 px-4 pt-1 pb-3" bind:this={panel}>
      {@render title()}
      {@render slider()}
      <div class="flex gap-3">{@render buttons(true)}</div>
    </div>
  </BottomSheet>
{:else if place && shown}
  <div
    role="dialog"
    aria-label="Radius of {shown.name}"
    class="absolute bottom-[calc(0.75rem+var(--safe-bottom,0px))] z-30 flex flex-col gap-3 rounded-2xl bg-light-100 p-4 shadow-popover ring-1 ring-hairline {aside
      ? 'right-[calc(0.75rem+var(--safe-right,0px))] w-[min(26rem,calc(100%-1.5rem))]'
      : 'left-1/2 w-[min(30rem,calc(100%-1.5rem))] -translate-x-1/2'}"
    transition:shift={{ y: 16 }}
    bind:this={panel}
    data-place-radius
  >
    <div class="flex items-center gap-2">
      {@render title()}
      {@render buttons(false)}
    </div>
    {@render slider()}
  </div>
{/if}
