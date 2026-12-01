import type { GeoPoint } from '#lib/browse/info/photoInfo.ts';
import { FLY_MAX_MS } from '#lib/map/motion.ts';
import type { Map as MapLibreMap } from 'maplibre-gl';

const SPEED = 1.2;
const CURVE = 1.42;
const TILE = 512;
const MAX_LAT = 85.051129;

export interface FlightEnd extends GeoPoint {
  zoom: number;
}

function world(at: GeoPoint): [number, number] {
  const lat = Math.max(-MAX_LAT, Math.min(MAX_LAT, at.lat));
  const sin = Math.sin((lat * Math.PI) / 180);
  return [(at.lon + 180) / 360, 0.5 - Math.log((1 + sin) / (1 - sin)) / (4 * Math.PI)];
}

function zoomOnly(w0: number, w1: number): number {
  return Math.abs(Math.log(w1 / w0)) / CURVE;
}

export function flightMs(from: FlightEnd, to: FlightEnd, span: number): number {
  const [x0, y0] = world(from);
  const [x1, y1] = world(to);
  const dx = ((x1 - x0 + 1.5) % 1) - 0.5;
  const u1 = Math.hypot(dx, y1 - y0) * TILE * 2 ** from.zoom;
  const w0 = span;
  const w1 = w0 / 2 ** (to.zoom - from.zoom);
  const rho2 = CURVE * CURVE;
  const factor = (descent: boolean): number => {
    const w = descent ? w1 : w0;
    const b =
      (w1 * w1 - w0 * w0 + (descent ? -1 : 1) * rho2 * rho2 * u1 * u1) / (2 * w * rho2 * u1);
    return Math.log(Math.sqrt(b * b + 1) - b);
  };
  const path = u1 < 0.000002 ? zoomOnly(w0, w1) : (factor(true) - factor(false)) / CURVE;
  const length = Number.isFinite(path) ? path : zoomOnly(w0, w1);
  return (1000 * length) / SPEED;
}

export function fly(map: MapLibreMap, at: GeoPoint, zoom: number): void {
  const centre = map.getCenter();
  const box = map.getContainer();
  const span = Math.max(box.clientWidth, box.clientHeight, 1);
  const natural = flightMs(
    { lat: centre.lat, lon: centre.lng, zoom: map.getZoom() },
    { ...at, zoom },
    span
  );
  map.flyTo({ center: [at.lon, at.lat], zoom, duration: Math.min(natural, FLY_MAX_MS) });
}
