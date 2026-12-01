<script lang="ts">
  import type { SavedPlace } from '#lib/api/places.ts';
  import type { GeoPoint } from '#lib/browse/info/photoInfo.ts';
  import MapCanvas from '#lib/components/map/MapCanvas.svelte';
  import { mapHref } from '#lib/map/mapArea.ts';
  import { mapConfig } from '#lib/map/mapConfig.svelte.ts';
  import { placePin } from '#lib/map/pin.ts';
  import { PlaceCircle } from '#lib/map/placeCircle.ts';
  import { starMark } from '#lib/map/placeStars.ts';
  import { Icon, Tooltip } from '@immich/ui';
  import { mdiArrowExpand } from '@mdi/js';
  import type { Map as MapLibreMap } from 'maplibre-gl';
  import { onMount, untrack } from 'svelte';

  type MapLibre = typeof import('maplibre-gl');

  let {
    point,
    label,
    photo,
    saved = null
  }: { point: GeoPoint; label: string; photo?: string; saved?: SavedPlace | null } = $props();

  const ZOOM = 15;

  let drawn = $state.raw<{ map: MapLibreMap; lib: MapLibre } | null>(null);

  function ready(map: MapLibreMap, lib: MapLibre): () => void {
    drawn = { map, lib };
    return () => {
      if (drawn?.map === map) drawn = null;
    };
  }

  function draw(map: MapLibreMap, lib: MapLibre, place: SavedPlace | null): () => void {
    const circle = place ? new PlaceCircle(map, lib) : null;
    if (place) circle?.show({ at: place, metres: place.radius_m });
    const star = place
      ? new lib.Marker({ element: starMark(), anchor: 'center' })
          .setLngLat([place.lon, place.lat])
          .addTo(map)
      : null;
    const pin = placePin(lib, map, point, { size: 'small' });
    return () => {
      pin.remove();
      star?.remove();
      circle?.destroy();
    };
  }

  $effect(() => {
    const at = drawn;
    const place = saved;
    if (!at) return;
    return untrack(() => draw(at.map, at.lib, place));
  });

  onMount(() => {
    void mapConfig.ensure().catch(() => undefined);
  });
</script>

<Tooltip text="Open on the map">
  {#snippet child({ props })}
    <a
      {...props}
      href={mapHref({ ...point, zoom: ZOOM }, photo)}
      aria-label="Open {label} on the map"
      class="group relative block h-38 overflow-hidden rounded-lg border border-hairline outline-none focus-visible:ring-2 focus-visible:ring-primary touch:h-44"
    >
      {#key `${point.lat},${point.lon}`}
        <MapCanvas
          class="pointer-events-none size-full"
          label="Map of {label}"
          style={mapConfig.style}
          view={{ ...point, zoom: ZOOM }}
          interactive={false}
          onReady={ready}
        />
      {/key}
      <span
        class="absolute top-2 right-2 grid size-7 place-items-center rounded-lg bg-light-100/90 text-light-950 shadow-sm group-hover:text-primary"
        aria-hidden="true"
      >
        <Icon icon={mdiArrowExpand} size="14px" />
      </span>
    </a>
  {/snippet}
</Tooltip>
