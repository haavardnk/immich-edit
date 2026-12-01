import type { GeoPoint } from '#lib/browse/info/photoInfo.ts';
import { followPoint, type ScreenPoint } from '#lib/map/followPoint.ts';
import { metresToPixels } from '#lib/map/mapScale.ts';
import type { MapInsets } from '#lib/map/placeCircle.ts';
import { tokenMs } from '#lib/motion/tokens.ts';
import type { Map as MapLibreMap } from 'maplibre-gl';
import { cubicOut } from 'svelte/easing';
import { prefersReducedMotion, Tween } from 'svelte/motion';

const CARD_HALF = 156;
const STAR_GAP = 24;
const RING_GAP = 8;
const EDGE = 8;

export class PlaceCardAnchor {
  point = $state.raw<ScreenPoint | null>(null);
  height = $state(0);
  #zoom = $state(0);
  #held = $state<number | null>(null);
  #lat: () => number;
  #radius: () => number;
  #ring: Tween<number>;

  constructor(lat: () => number, radius: () => number) {
    this.#lat = lat;
    this.#radius = radius;
    this.#ring = Tween.of(() => this.#held ?? radius(), {
      duration: () => (prefersReducedMotion.current ? 0 : tokenMs('--transition-duration-base')),
      easing: cubicOut
    });
  }

  get #reach(): number {
    const ring = metresToPixels(this.#ring.current, this.#lat(), this.#zoom) + RING_GAP;
    return Math.max(STAR_GAP, ring);
  }

  get above(): boolean {
    return !!this.point && this.point.y - this.#reach - this.height >= EDGE;
  }

  get left(): number {
    const point = this.point;
    return point ? Math.min(Math.max(CARD_HALF, point.x), point.width - CARD_HALF) : 0;
  }

  get top(): number {
    const point = this.point;
    if (!point) return 0;
    if (this.above) return point.y - this.#reach;
    return Math.max(EDGE, Math.min(point.y + this.#reach, point.height - this.height - EDGE));
  }

  get insets(): MapInsets {
    return { top: this.height + EDGE, right: 0, bottom: 0, left: 0 };
  }

  follow(map: MapLibreMap, at: GeoPoint): () => void {
    return followPoint(map, at, (next) => {
      this.point = next;
      this.#zoom = map.getZoom();
    });
  }

  hold(): void {
    this.#held ??= this.#radius();
  }

  release(): void {
    this.#held = null;
  }
}
