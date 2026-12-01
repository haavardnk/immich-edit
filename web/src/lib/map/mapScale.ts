const METRES_PER_PIXEL_AT_ZOOM_0 = 78_271.517;

export function metresToPixels(metres: number, lat: number, zoom: number): number {
  const perPixel = (METRES_PER_PIXEL_AT_ZOOM_0 * Math.cos((lat * Math.PI) / 180)) / 2 ** zoom;
  return metres / perPixel;
}

export function zoomToFit(metres: number, lat: number, zoom: number, pixels: number): number {
  return zoom + Math.log2(pixels / metresToPixels(metres, lat, zoom));
}
