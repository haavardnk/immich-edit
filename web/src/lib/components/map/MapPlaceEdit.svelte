<script lang="ts">
  import type { MapMarker } from '#lib/api/map.ts';
  import { coordinateLabel, type GeoPoint } from '#lib/browse/info/photoInfo.ts';
  import TextInput from '#lib/components/TextInput.svelte';
  import PlaceCaption from '#lib/components/map/PlaceCaption.svelte';
  import PlaceRadiusSlider from '#lib/components/map/PlaceRadiusSlider.svelte';
  import { spotLine } from '#lib/geotag/placeSuggestions.ts';
  import { idsNear } from '#lib/geotag/spots.ts';
  import { followPoint, type ScreenPoint } from '#lib/map/followPoint.ts';
  import { PlaceCardAnchor } from '#lib/map/placeCardAnchor.svelte.ts';
  import { fitCircle } from '#lib/map/placeCircle.ts';
  import { PLACE_ZOOM, type PlaceEditor } from '#lib/map/placeEditor.svelte.ts';
  import type { PlaceStars } from '#lib/map/placeStars.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiStar, mdiStarOutline } from '@mdi/js';
  import type { Map as MapLibreMap } from 'maplibre-gl';
  import { untrack } from 'svelte';

  let {
    editor,
    map,
    markers,
    stars,
    touch
  }: {
    editor: PlaceEditor;
    map: MapLibreMap | null;
    markers: readonly MapMarker[];
    stars: PlaceStars | null;
    touch: boolean;
  } = $props();

  let origin = $state<ScreenPoint | null>(null);

  const edit = $derived(editor.edit);
  const kind = $derived(edit?.kind ?? null);
  const movingId = $derived(edit?.kind === 'move' ? edit.place.id : null);
  const title = $derived(edit?.kind === 'move' ? edit.place.name : 'New place');
  const line = $derived(
    edit
      ? [editor.where ? spotLine(editor.where) : '', coordinateLabel(edit.at.lat, edit.at.lon)]
          .filter(Boolean)
          .join(' · ')
      : ''
  );
  const anchor = new PlaceCardAnchor(
    () => editor.edit?.at.lat ?? 0,
    () => editor.createRadius
  );
  const spot = $derived(
    edit ? { city: null, state: null, country: null, ...editor.where, ...edit.at } : null
  );
  const inside = $derived(
    spot ? idsNear(markers, editor.dragged ?? spot, editor.createRadius).length : 0
  );

  $effect(() => {
    const layer = stars;
    if (!layer || touch || !kind) return;
    if (kind === 'move' && movingId) {
      const id = movingId;
      untrack(() => layer.edit(id, editor.place, drag));
      return () => untrack(() => layer.edit(null));
    }
    const at = untrack(() => editor.edit?.at ?? null);
    untrack(() => layer.ghost(at, editor.place, drag));
    return () => untrack(() => layer.ghost(null));
  });

  $effect(() => {
    const layer = stars;
    if (!layer || !touch) return;
    const id = movingId;
    untrack(() => layer.hide(id));
    return () => untrack(() => layer.hide(null));
  });

  $effect(() => {
    const target = map;
    if (!target || !touch || !kind) return;
    const at = untrack(() => editor.edit?.at);
    if (at) {
      untrack(() =>
        target.jumpTo({
          center: [at.lon, at.lat],
          zoom: Math.max(target.getZoom(), PLACE_ZOOM)
        })
      );
    }
    const settle = (): void => {
      const center = target.getCenter();
      editor.place({ lat: center.lat, lon: center.lng });
    };
    target.on('moveend', settle);
    return () => target.off('moveend', settle);
  });

  $effect(() => {
    const target = map;
    const at = edit?.at;
    if (!target || touch || kind !== 'create' || !at) return;
    return anchor.follow(target, at);
  });

  $effect(() => {
    const target = map;
    const from = edit?.kind === 'move' ? edit.place : null;
    origin = null;
    if (!target || touch || !from) return;
    return followPoint(target, from, (next) => (origin = next));
  });

  $effect(() => {
    if (!kind) return;
    const key = (event: KeyboardEvent): void => {
      if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        editor.cancel();
      } else if (event.key === 'Enter' && kind === 'move') {
        event.preventDefault();
        void editor.done();
      }
    };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  });

  function drag(at: GeoPoint): void {
    editor.dragged = at;
  }

  function slide(next: number): void {
    if (!touch) anchor.hold();
    editor.draft = next;
  }

  async function resize(next: number): Promise<void> {
    slide(next);
    const at = editor.dragged ?? editor.edit?.at;
    if (touch || !map || !at) return;
    await fitCircle(map, { at, metres: next }, anchor.insets);
    if (editor.draft === next) anchor.release();
  }

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    void editor.done();
  }
</script>

{#snippet nameForm(compact: boolean)}
  <form class="flex flex-col gap-2" onsubmit={submit}>
    <TextInput label="Place name" bind:value={editor.name} maxlength={80} autofocus />
    <div class={compact ? 'mt-1' : 'mt-2'}>
      <PlaceRadiusSlider
        radius={editor.createRadius}
        name={editor.name.trim() || 'New place'}
        oninput={slide}
        onchange={(next) => void resize(next)}
      />
    </div>
    <div class="flex items-center justify-end gap-2">
      <Button
        size={compact ? 'small' : 'large'}
        variant="ghost"
        color="secondary"
        class={compact ? '' : 'flex-1'}
        onclick={() => editor.cancel()}
      >
        Cancel
      </Button>
      <Button
        type="submit"
        size={compact ? 'small' : 'large'}
        class={compact ? '' : 'flex-1'}
        loading={editor.busy}
        disabled={!editor.name.trim()}
      >
        Save
      </Button>
    </div>
  </form>
{/snippet}

{#if edit}
  {#if origin}
    <span
      class="pointer-events-none absolute z-10 size-8 -translate-1/2 rounded-full border-2 border-dashed border-light-950/70"
      style:left="{origin.x}px"
      style:top="{origin.y}px"
      data-place-origin
    ></span>
  {/if}
  {#if touch}
    <div
      class="pointer-events-none absolute top-1/2 left-1/2 z-20 grid size-16 -translate-1/2 place-items-center rounded-full ring-2 ring-light-950/85"
      data-place-mark
    >
      <span
        class="grid size-8 place-items-center rounded-full bg-light-100 shadow-lg ring-2 ring-primary"
      >
        <Icon
          icon={kind === 'move' ? mdiStar : mdiStarOutline}
          size="16px"
          class="text-primary"
          aria-hidden
        />
      </span>
    </div>
    <p
      class="pointer-events-none absolute top-[calc(50%+3rem)] left-1/2 z-20 max-w-[90%] -translate-x-1/2 truncate rounded-full bg-light-100 px-3.5 py-2 text-sm text-light-950 shadow-popover tabular-nums"
      role="status"
    >
      {line}
    </p>
  {/if}
  {#if kind === 'move' || touch}
    <div
      class="absolute top-3 left-1/2 z-30 flex max-w-[calc(100%-1.5rem)] -translate-x-1/2 items-center gap-3 rounded-xl bg-light-100 py-1.5 ps-3.5 pe-1.5 text-sm text-light-950 shadow-popover ring-1 ring-hairline"
      role="toolbar"
      aria-label={kind === 'move' ? `Move ${title}` : 'New place'}
      data-place-edit
    >
      <Icon icon={mdiStar} size="16px" class="shrink-0 text-primary" aria-hidden />
      <span class="min-w-0 truncate touch:leading-tight">
        {kind === 'move' ? `Moving ${title}` : 'New place'}
        <span class="text-dark/65 touch:block touch:text-caption">
          <span class="touch:hidden">·</span>
          {touch ? 'Pan the map under the mark' : 'drag the star, then Done'}
        </span>
      </span>
      {#if kind === 'move'}
        <Button
          size="small"
          variant="ghost"
          color="secondary"
          class="touch:h-11"
          onclick={() => editor.cancel()}
        >
          Cancel
        </Button>
        <Button
          size="small"
          class="touch:h-11"
          loading={editor.busy}
          onclick={() => void editor.done()}
        >
          Done
        </Button>
      {/if}
    </div>
  {/if}
  {#if kind === 'create' && touch}
    <div
      class="absolute inset-x-0 bottom-0 z-30 rounded-t-2xl bg-light px-4 pt-4 pb-[calc(1rem+var(--safe-bottom,0px))] shadow-popover"
      role="dialog"
      aria-label="New place"
    >
      {@render nameForm(false)}
    </div>
  {:else if kind === 'create' && anchor.point && spot}
    <div
      class="absolute z-30 w-78 -translate-x-1/2 rounded-xl bg-light-100 p-3 shadow-popover ring-1 ring-hairline"
      class:-translate-y-full={anchor.above}
      style:left="{anchor.left}px"
      style:top="{anchor.top}px"
      bind:offsetHeight={anchor.height}
      role="dialog"
      aria-label="New place"
      data-place-new
    >
      <p class="text-sm font-semibold text-light-950">New place</p>
      <div class="mb-2">
        <PlaceCaption count={inside} {spot} />
      </div>
      {@render nameForm(true)}
    </div>
  {/if}
{/if}
