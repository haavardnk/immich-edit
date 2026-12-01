import { metresToPixels, zoomToFit } from '#lib/map/mapScale.ts';
import { describe, expect, it } from 'vitest';

describe('map scale', () => {
  it('doubles the pixels with each zoom level', () => {
    const at14 = metresToPixels(100, 60, 14);
    expect(metresToPixels(100, 60, 15)).toBeCloseTo(at14 * 2);
  });

  it('draws a hundred metres at the equator from the web mercator scale', () => {
    expect(metresToPixels(100, 0, 15)).toBeCloseTo(41.87, 1);
  });

  it('finds the zoom where a radius fills the wanted pixels', () => {
    const zoom = zoomToFit(1000, 60.39, 16, 120);
    expect(metresToPixels(1000, 60.39, zoom)).toBeCloseTo(120);
  });
});
