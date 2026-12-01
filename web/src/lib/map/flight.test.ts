import { flightMs, fly } from '#lib/map/flight.ts';
import { FLY_MAX_MS } from '#lib/map/motion.ts';
import type { Map as MapLibreMap } from 'maplibre-gl';
import { describe, expect, it, vi } from 'vitest';

const BERGEN = { lat: 60.39, lon: 5.32 };
const NEARBY = { lat: 60.4, lon: 5.34 };
const TOKYO = { lat: 35.6762, lon: 139.6503 };
const SPAN = 1000;

function fakeMap(zoom: number) {
  const flyTo = vi.fn();
  const map = {
    getCenter: () => ({ lat: BERGEN.lat, lng: BERGEN.lon }),
    getZoom: () => zoom,
    getContainer: () => ({ clientWidth: SPAN, clientHeight: 600 }),
    flyTo
  } as unknown as MapLibreMap;
  return { map, flyTo };
}

describe('flight', () => {
  it('takes no time to stay put', () => {
    expect(flightMs({ ...BERGEN, zoom: 12 }, { ...BERGEN, zoom: 12 }, SPAN)).toBe(0);
  });

  it('times a zoom in place by its curve', () => {
    const ms = flightMs({ ...BERGEN, zoom: 15 }, { ...BERGEN, zoom: 16 }, SPAN);
    expect(ms).toBeCloseTo((1000 * Math.log(2)) / 1.42 / 1.2, 0);
  });

  it('keeps a near hop under the cap and a far one over it', () => {
    expect(flightMs({ ...BERGEN, zoom: 14 }, { ...NEARBY, zoom: 15 }, SPAN)).toBeLessThan(
      FLY_MAX_MS
    );
    expect(flightMs({ ...BERGEN, zoom: 10 }, { ...TOKYO, zoom: 15 }, SPAN)).toBeGreaterThan(
      FLY_MAX_MS
    );
  });

  it('crosses the antimeridian the short way', () => {
    const across = flightMs({ lat: 0, lon: 179, zoom: 8 }, { lat: 0, lon: -179, zoom: 8 }, SPAN);
    const along = flightMs({ lat: 0, lon: 0, zoom: 8 }, { lat: 0, lon: 2, zoom: 8 }, SPAN);
    expect(across).toBeCloseTo(along, 3);
  });

  it('caps a far flight instead of letting MapLibre drop it to a jump', () => {
    const { map, flyTo } = fakeMap(10);
    fly(map, TOKYO, 15);
    expect(flyTo).toHaveBeenCalledWith({
      center: [TOKYO.lon, TOKYO.lat],
      zoom: 15,
      duration: FLY_MAX_MS
    });
  });

  it('keeps a near flight at its natural pace', () => {
    const { map, flyTo } = fakeMap(14);
    fly(map, NEARBY, 15);
    const duration = flyTo.mock.calls[0]?.[0].duration;
    expect(duration).toBeGreaterThan(0);
    expect(duration).toBeLessThan(FLY_MAX_MS);
  });
});
