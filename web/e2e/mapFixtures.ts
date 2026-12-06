import { expect, type Page } from '@playwright/test';
import { restingBox, settledValue } from './animations';
import { installMocks, numberedAssets, type MockLocatedAsset, type MockMapMarker } from './helpers';
import type { PlacesMock } from './placesMocks';

export const ASSETS = numberedAssets(5).map((asset, index) => ({
  ...asset,
  isFavorite: index === 0
}));

export const MARKERS: MockMapMarker[] = [
  { id: ASSETS[0]!.id, lat: 60.3975, lon: 5.324, city: 'Bergen' },
  { id: ASSETS[1]!.id, lat: 60.3913, lon: 5.3221, city: 'Bergen' },
  { id: ASSETS[2]!.id, lat: 60.6289, lon: 6.4153, city: 'Voss' },
  { id: ASSETS[3]!.id, lat: 59.9139, lon: 10.7522, city: 'Oslo' }
];

export const BRYGGEN = {
  name: 'Bryggen',
  detail: 'Bergen, Vestland, Norway',
  lat: 60.3975,
  lon: 5.324
};

export const GEILO = { name: 'Geilo', detail: 'Hol, Buskerud, Norway', lat: 60.534, lon: 8.206 };

export const BERGEN = { city: 'Bergen', state: 'Vestland', country: 'Norway' };

export type LocationWrite = { ids: string[]; latitude: number; longitude: number };

export function pointWrite(items: readonly MockLocatedAsset[]): LocationWrite {
  const first = items[0];
  if (!first) throw new Error('a location write without photos');
  const { latitude, longitude } = first;
  if (items.some((item) => item.latitude !== latitude || item.longitude !== longitude)) {
    throw new Error('a single location went to several points');
  }
  return { ids: items.map((item) => item.id), latitude, longitude };
}

export async function openMap(page: Page): Promise<void> {
  await installMocks(page, { assets: ASSETS, mapMarkers: MARKERS });
  await page.goto('/map');
  await expect(page.locator('[data-map-cluster], [data-map-photo]').first()).toBeVisible({
    timeout: 15_000
  });
}

export const PHOTOS = '[data-map-sheet], aside[aria-label="Photos in view"]:not([aria-hidden])';

export async function openTray(page: Page): Promise<void> {
  const pill = page.locator('[data-map-pill]');
  const toggle = page.getByRole('button', { name: 'Side panel' });
  await expect(page.locator(`[data-map-pill], ${PHOTOS}`).or(toggle).first()).toBeVisible();
  if (await pill.isVisible()) await pill.tap();
  else if ((await toggle.isVisible()) && (await toggle.getAttribute('aria-pressed')) === 'false') {
    await toggle.tap();
  }
  await expect(page.locator(PHOTOS).first()).toBeVisible();
  await restingBox(page.locator(PHOTOS).first());
}

export async function chooseOnMap(page: Page): Promise<void> {
  await page
    .getByRole('group', { name: 'Location' })
    .getByRole('button', { name: 'Choose on map…' })
    .click();
}

export async function confirmDrop(page: Page, verb: 'Move' | 'Place'): Promise<void> {
  const card = page.locator('[data-drop-confirm]');
  await expect(card).toBeVisible();
  await expect(card.getByRole('button', { name: verb, exact: true })).toBeFocused();
  await card.getByRole('button', { name: verb, exact: true }).click();
  await expect(card).toHaveCount(0);
}

export async function onTop(page: Page, x: number, y: number, selector: string): Promise<boolean> {
  return page.evaluate(
    ({ x, y, selector }) => document.elementFromPoint(x, y)?.closest(selector) !== null,
    { x, y, selector }
  );
}

export function markers(page: Page) {
  return page.locator('[data-map-cluster], [data-map-photo]');
}

export const PLACED = numberedAssets(4).map((asset, index) => {
  const spot = index < 2 ? [60.3975, 5.324, 'Bergen'] : [59.9139, 10.7522, 'Oslo'];
  return index % 2 === 0
    ? {
        ...asset,
        exifInfo: { latitude: spot[0], longitude: spot[1], city: spot[2], country: 'Norway' }
      }
    : asset;
}) as ReturnType<typeof numberedAssets>;

export const PLACED_MARKERS: MockMapMarker[] = [
  { id: PLACED[0]!.id, lat: 60.3975, lon: 5.324, city: 'Bergen' },
  { id: PLACED[2]!.id, lat: 59.9139, lon: 10.7522, city: 'Oslo' }
];

export async function openPlacing(
  page: Page,
  writes: LocationWrite[],
  places?: PlacesMock
): Promise<void> {
  await installMocks(page, {
    assets: PLACED,
    mapMarkers: PLACED_MARKERS,
    places,
    placeName: BERGEN,
    metadataPushConsented: true,
    onLocations: (items) => writes.push(pointWrite(items))
  });
  await page.goto('/map');
  await expect(markers(page)).toHaveCount(2);
}

export const STACK = numberedAssets(3);

export const STACK_MARKERS: MockMapMarker[] = [
  { id: STACK[0]!.id, lat: 60.3975, lon: 5.324, city: 'Bergen' },
  { id: STACK[1]!.id, lat: 60.3975, lon: 5.324, city: 'Bergen' },
  { id: STACK[2]!.id, lat: 59.9139, lon: 10.7522, city: 'Oslo' }
];

export async function openStack(page: Page, writes: LocationWrite[] = []): Promise<void> {
  await installMocks(page, {
    assets: STACK,
    mapMarkers: STACK_MARKERS,
    placeName: BERGEN,
    metadataPushConsented: true,
    onLocations: (items) => writes.push(pointWrite(items))
  });
  await page.goto('/map');
  await expect(markers(page)).toHaveCount(2);
}

export const STACK_PIN = `[data-map-cluster="2"], [data-map-photo="${STACK[0]!.id}"]`;

export function stack(page: Page) {
  return page.locator(STACK_PIN);
}

export function mapView(page: Page): string {
  return new URL(page.url()).searchParams.get('at') ?? '';
}

export function restingView(
  page: Page,
  wanted: (at: string) => boolean = () => true
): Promise<string> {
  return settledValue(() => mapView(page), {
    intervals: [400],
    accept: (at) => at !== '' && wanted(at)
  });
}

export function focusedView(page: Page): Promise<string> {
  return restingView(page, (at) => at.endsWith(',12.00'));
}

export async function pointOnMap(
  page: Page,
  lat: number,
  lon: number
): Promise<{ x: number; y: number }> {
  const view = await restingView(page);
  const [centerLat, centerLon, zoom] = view.split(',').map(Number) as [number, number, number];
  const world = 512 * 2 ** zoom;
  const x = (value: number): number => ((value + 180) / 360) * world;
  const y = (value: number): number => {
    const rad = (value * Math.PI) / 180;
    return ((1 - Math.log(Math.tan(rad) + 1 / Math.cos(rad)) / Math.PI) / 2) * world;
  };
  const box = (await page
    .getByRole('region', { name: 'Map of your photos' })
    .locator('canvas')
    .boundingBox())!;
  return {
    x: box.x + box.width / 2 + x(lon) - x(centerLon),
    y: box.y + box.height / 2 + y(lat) - y(centerLat)
  };
}
