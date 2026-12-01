import type { GeoPoint } from '#lib/browse/info/photoInfo.ts';
import { metresToPixels, zoomToFit } from '#lib/map/mapScale.ts';
import type { PlaceCircleSpec } from '#lib/map/placeEditor.svelte.ts';
import { tokenMs } from '#lib/motion/tokens.ts';
import type { Map as MapLibreMap, Marker } from 'maplibre-gl';

type MapLibre = typeof import('maplibre-gl');

export interface MapInsets {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

const NO_INSETS: MapInsets = { top: 0, right: 0, bottom: 0, left: 0 };
const ROOM_MARGIN = 32;
const MAX_FIT_ZOOM = 17;

export function fitCircle(
  map: MapLibreMap,
  circle: PlaceCircleSpec,
  insets: MapInsets = NO_INSETS,
  always = false
): Promise<void> {
  const box = map.getContainer();
  const wide = box.clientWidth - insets.left - insets.right;
  const tall = box.clientHeight - insets.top - insets.bottom;
  const room = Math.min(wide, tall) / 2 - ROOM_MARGIN;
  if (room <= 0) return Promise.resolve();
  const { at, metres } = circle;
  const zoom = map.getZoom();
  if (!always && metresToPixels(metres, at.lat, zoom) <= room) return Promise.resolve();
  const settled = new Promise<void>((resolve) => map.once('moveend', () => resolve()));
  map.easeTo({
    center: [at.lon, at.lat],
    zoom: Math.min(zoomToFit(metres, at.lat, zoom, room), MAX_FIT_ZOOM),
    offset: [(insets.left - insets.right) / 2, (insets.top - insets.bottom) / 2]
  });
  return settled;
}

export class PlaceCircle {
  #map: MapLibreMap;
  #marker: Marker;
  #ring: HTMLSpanElement;
  #shown: PlaceCircleSpec | null = null;
  #centred = false;
  #hiding: ReturnType<typeof setTimeout> | null = null;

  constructor(map: MapLibreMap, lib: MapLibre) {
    this.#map = map;
    const element = document.createElement('div');
    element.className = 'pointer-events-none';
    element.dataset['placeCircle'] = '';
    element.hidden = true;
    const ring = document.createElement('span');
    ring.className =
      'absolute block -translate-1/2 rounded-full border-2 border-primary/80 bg-primary/12 data-leaving:scale-90 data-leaving:opacity-0 starting:scale-75 starting:opacity-0 motion-safe:transition-[width,height,opacity,scale] motion-safe:duration-base motion-safe:ease-standard motion-safe:data-zooming:transition-[opacity,scale] motion-safe:data-leaving:ease-exit';
    element.append(ring);
    this.#ring = ring;
    this.#marker = new lib.Marker({ element, anchor: 'center' }).setLngLat([0, 0]).addTo(map);
    const canvas = map.getCanvas();
    canvas.after(element);
    map.on('zoomstart', this.#zooming);
    map.on('zoomend', this.#settled);
    map.on('zoom', this.#size);
    map.on('move', this.#follow);
  }

  show(circle: PlaceCircleSpec | null, centred = false): void {
    this.#centred = centred;
    if (!circle) {
      this.#hide();
      return;
    }
    const revealing = this.#shown === null;
    this.#shown = circle;
    if (this.#hiding) clearTimeout(this.#hiding);
    this.#hiding = null;
    delete this.#ring.dataset['leaving'];
    this.#place(centred ? this.#centre() : circle.at);
    this.#size();
    if (revealing) this.#marker.getElement().hidden = false;
  }

  destroy(): void {
    if (this.#hiding) clearTimeout(this.#hiding);
    this.#map.off('zoomstart', this.#zooming);
    this.#map.off('zoomend', this.#settled);
    this.#map.off('zoom', this.#size);
    this.#map.off('move', this.#follow);
    this.#marker.remove();
  }

  #hide(): void {
    if (!this.#shown) return;
    this.#shown = null;
    this.#ring.dataset['leaving'] = '';
    this.#hiding = setTimeout(() => {
      this.#hiding = null;
      this.#marker.getElement().hidden = true;
      delete this.#ring.dataset['leaving'];
    }, tokenMs('--transition-duration-base'));
  }

  #centre(): GeoPoint {
    const centre = this.#map.getCenter();
    return { lat: centre.lat, lon: centre.lng };
  }

  #place(at: GeoPoint): void {
    this.#marker.setLngLat([at.lon, at.lat]);
  }

  #size = (): void => {
    const circle = this.#shown;
    if (!circle) return;
    const lat = this.#centred ? this.#centre().lat : circle.at.lat;
    const diameter = 2 * metresToPixels(circle.metres, lat, this.#map.getZoom());
    this.#ring.style.width = `${diameter}px`;
    this.#ring.style.height = `${diameter}px`;
  };

  #follow = (): void => {
    if (this.#shown && this.#centred) this.#place(this.#centre());
  };

  #zooming = (): void => {
    this.#ring.dataset['zooming'] = '';
  };

  #settled = (): void => {
    delete this.#ring.dataset['zooming'];
  };
}
