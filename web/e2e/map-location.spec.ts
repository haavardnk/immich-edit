import { expect, test, type Page } from '@playwright/test';
import { restingBox } from './animations';
import { openBulkLocation, openTouchLocation, pick } from './browse';
import { installMocks, type MockLocatedAsset } from './helpers';
import {
  ASSETS,
  MARKERS,
  BRYGGEN,
  GEILO,
  BERGEN,
  type LocationWrite,
  pointWrite,
  chooseOnMap,
  confirmDrop,
  PLACED,
  openPlacing,
  STACK,
  openStack,
  stack,
  mapView,
  restingView
} from './mapFixtures';
import { selectTwo } from './touchShell';

test('the location picker searches a place and saves it', async ({ page }) => {
  const writes: LocationWrite[] = [];
  await installMocks(page, {
    assets: ASSETS,
    mapSearch: true,
    mapPlaces: [BRYGGEN],
    placeName: BERGEN,
    metadataPushConsented: true,
    onLocations: (items) => writes.push(pointWrite(items))
  });
  await page.goto('/photos');
  await pick(page, 'IMG_0005.ARW');
  await pick(page, 'IMG_0004.ARW');
  await openBulkLocation(page);
  await chooseOnMap(page);

  const dialog = page.getByRole('dialog', { name: 'Set location' });
  await expect(dialog).toContainText('2 photos');
  await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeDisabled();
  await dialog.getByRole('textbox', { name: 'Search for a place' }).fill('bryg');
  await dialog
    .getByRole('list', { name: 'Places' })
    .getByRole('button', { name: /Bryggen/ })
    .click();
  await expect(
    dialog.getByRole('status').filter({ hasText: 'Bergen, Vestland, Norway' })
  ).toBeVisible();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();

  await expect(dialog).toHaveCount(0);
  expect(writes).toEqual(
    [{ ids: [ASSETS[4]!.id, ASSETS[3]!.id].sort(), latitude: 60.3975, longitude: 5.324 }].map(
      (write) => ({ ...write, ids: expect.arrayContaining(write.ids) as unknown as string[] })
    )
  );
  await expect(page.getByText('Location set for 2 photos')).toBeVisible();
});

const ADDRESSES = [
  {
    name: 'Bryggen 15',
    detail: 'Skuteviken, Bergen, Vestland, Norway',
    lat: 60.39667,
    lon: 5.32433
  },
  {
    name: 'Bryggens Museum',
    detail: 'Dreggsallmenningen 3, Bergen, Vestland, Norway',
    lat: 60.39782,
    lon: 5.32224
  }
];

async function searchAddress(page: Page, writes: LocationWrite[], touch: boolean): Promise<void> {
  const dialog = page.getByRole('dialog', { name: /Set location/ });
  await dialog.getByRole('textbox', { name: 'Search for a place' }).fill('bryggen');
  const found = dialog.getByRole('list', { name: 'Places' });
  const museum = found.getByRole('button', { name: /Bryggens Museum/ });
  await expect(museum.locator('span > span').last()).toHaveText(
    'Dreggsallmenningen 3, Bergen, Vestland, Norway'
  );
  const address = found.getByRole('button', { name: /Bryggen 15/ });
  await (touch ? address.tap() : address.click());
  const save = dialog.getByRole('button', { name: 'Save', exact: true });
  await (touch ? save.tap() : save.click());
  await expect(dialog).toHaveCount(0);
  expect(writes).toMatchObject([{ latitude: 60.39667, longitude: 5.32433 }]);
}

function addressMocks(writes: LocationWrite[]) {
  return {
    assets: ASSETS,
    mapSearch: true,
    mapPlaces: ADDRESSES,
    placeName: BERGEN,
    metadataPushConsented: true,
    onLocations: (items: MockLocatedAsset[]) => writes.push(pointWrite(items))
  };
}

test('the location picker finds a street address', async ({ page }) => {
  const writes: LocationWrite[] = [];
  await installMocks(page, addressMocks(writes));
  await page.goto('/photos');
  await pick(page, 'IMG_0001.ARW');
  await pick(page, 'IMG_0002.ARW');
  await openBulkLocation(page);
  await chooseOnMap(page);
  await searchAddress(page, writes, false);
});

test.describe('location picker on touch', { tag: '@touch' }, () => {
  test('finds a street address', async ({ page }) => {
    const writes: LocationWrite[] = [];
    await installMocks(page, addressMocks(writes));
    await page.goto('/photos');
    await selectTwo(page);
    await openTouchLocation(page);
    await page
      .getByRole('dialog', { name: 'Location' })
      .getByRole('button', { name: 'Choose on map' })
      .tap();
    await searchAddress(page, writes, true);
  });
});

test('a selection on the map moves to its new location', async ({ page }) => {
  await installMocks(page, {
    assets: ASSETS,
    mapMarkers: [MARKERS[0]!, MARKERS[3]!],
    mapSearch: true,
    mapPlaces: [GEILO],
    placeName: { city: 'Geilo', state: 'Buskerud', country: 'Norway' },
    metadataPushConsented: true
  });
  await page.goto('/map');
  const panel = page.getByRole('complementary', { name: 'Photos in view' });
  await expect(panel).toContainText('Bergen and Oslo');
  const oslo = page.locator(`[data-map-photo="${ASSETS[3]!.id}"]`);
  await expect(oslo).toBeVisible();
  const before = (await oslo.boundingBox())!;
  const tile = panel.locator('[role="group"][data-name="IMG_0004.ARW"]');
  await tile.hover();
  await tile.getByRole('button', { name: 'Select', exact: true }).click();
  await openBulkLocation(page);
  await chooseOnMap(page);
  const dialog = page.getByRole('dialog', { name: /^(Set|Edit) location$/ });
  await dialog.getByRole('textbox', { name: 'Search for a place' }).fill('geil');
  await dialog.getByRole('list', { name: 'Places' }).getByRole('button', { name: /Geilo/ }).click();
  await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeEnabled();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(panel).not.toContainText('Oslo');
  await expect(panel).toContainText('Geilo');
  await expect(oslo).toHaveCount(1);
  await expect
    .poll(async () => ((await oslo.boundingBox())?.x ?? before.x) - before.x)
    .toBeLessThan(-100);
});

test('photos without a location are dragged from the panel onto the map', async ({ page }) => {
  const writes: LocationWrite[] = [];
  await openPlacing(page, writes);
  const panel = page.getByRole('complementary', { name: 'Photos in view' });
  await panel.getByRole('radio', { name: 'No location' }).click();
  await expect(panel).toContainText('2 photos without location');
  await expect(panel).toContainText('Drag photos onto the map to place them');
  const tile = panel.locator('[role="group"][data-name="IMG_0002.ARW"]');
  const map = page.getByRole('region', { name: 'Map of your photos' });
  const box = (await map.boundingBox())!;
  await tile.hover();
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 8 });
  await expect(page.getByRole('status').filter({ hasText: 'Drop to place 1 photo' })).toBeVisible();
  await expect(page.locator('[data-drop-pin]')).toBeVisible();
  await page.mouse.up();

  await confirmDrop(page, 'Place');
  await expect.poll(() => writes.length).toBe(1);
  expect(writes[0]!.ids).toEqual([PLACED[1]!.id]);
  await expect(tile).toHaveCount(0);
  await expect(panel).toContainText('1 photo without location');
  await expect(page.locator('[data-drop-pin]')).toHaveCount(0);
});

test('dragging a selected photo places the whole selection', async ({ page }) => {
  const writes: LocationWrite[] = [];
  await openPlacing(page, writes);
  const panel = page.getByRole('complementary', { name: 'Photos in view' });
  await panel.getByRole('radio', { name: 'No location' }).click();
  for (const name of ['IMG_0002.ARW', 'IMG_0004.ARW']) {
    const tile = panel.locator(`[role="group"][data-name="${name}"]`);
    await tile.hover();
    await tile.getByRole('button', { name: 'Select', exact: true }).click();
    await expect(tile).toHaveAttribute('data-selected', 'true');
  }
  const map = page.getByRole('region', { name: 'Map of your photos' });
  const box = (await map.boundingBox())!;
  await panel.locator('[role="group"][data-name="IMG_0004.ARW"]').hover();
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 3, box.y + box.height / 2, { steps: 8 });
  await expect(
    page.getByRole('status').filter({ hasText: 'Drop to place 2 photos' })
  ).toBeVisible();
  await page.mouse.up();
  await confirmDrop(page, 'Place');
  await expect.poll(() => writes.length).toBe(1);
  expect([...writes[0]!.ids].sort()).toEqual([PLACED[1]!.id, PLACED[3]!.id]);
  await expect(panel).toContainText('Every photo matching these filters has a location.');
});

test('a photo marker is dragged to a new spot', async ({ page }) => {
  const writes: LocationWrite[] = [];
  await openPlacing(page, writes);
  const oslo = page.locator(`[data-map-photo="${PLACED[2]!.id}"]`);
  const start = (await oslo.boundingBox())!;
  const from = { x: start.x + start.width / 2, y: start.y + start.height / 2 };
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await expect(oslo).toHaveAttribute('data-dragging', '');
  await page.mouse.move(from.x - 200, from.y + 40, { steps: 10 });
  const pin = page.locator('[data-drag-pin]');
  await expect(pin).toBeVisible();
  const tip = (await pin.boundingBox())!;
  expect(Math.abs(tip.x + tip.width / 2 - (from.x - 200))).toBeLessThan(3);
  expect(Math.abs(tip.y + tip.height - (from.y + 40))).toBeLessThan(3);
  await page.mouse.up();
  await expect(pin).toHaveCount(0);

  await confirmDrop(page, 'Move');
  await expect.poll(() => writes.length).toBe(1);
  expect(writes[0]!.ids).toEqual([PLACED[2]!.id]);
  expect(writes[0]!.longitude).toBeLessThan(10.7522);
  await expect
    .poll(async () => ((await oslo.boundingBox())?.x ?? start.x) - start.x)
    .toBeLessThan(-150);
  await expect(page.getByRole('complementary', { name: 'Photos in view' })).toContainText(
    '2 photos in view'
  );
});

test('Escape puts a dragged marker back and a quick grab pans instead', async ({ page }) => {
  const writes: LocationWrite[] = [];
  await openStack(page, writes);
  const box = await restingBox(stack(page));
  const from = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await expect(stack(page)).toHaveAttribute('data-dragging', '');
  await page.mouse.move(from.x + 200, from.y + 40, { steps: 8 });
  await expect(page.locator('[data-drag-pin]')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-drag-pin]')).toHaveCount(0);
  await page.mouse.up();
  expect(Math.abs((await restingBox(stack(page))).x - box.x)).toBeLessThan(2);
  await expect(page.locator('[data-drop-confirm]')).toHaveCount(0);
  expect(writes).toEqual([]);

  const at = mapView(page);
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x + 150, from.y, { steps: 8 });
  await page.mouse.up();
  await restingView(page, (view) => view !== at);
  await expect(page.locator('[data-drop-confirm]')).toHaveCount(0);
  expect(writes).toEqual([]);
});

test('cancelling the drop card leaves the photos where they were', async ({ page }) => {
  const writes: LocationWrite[] = [];
  await openStack(page, writes);
  const box = await restingBox(stack(page));
  const from = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await expect(stack(page)).toHaveAttribute('data-dragging', '');
  await page.mouse.move(from.x + 200, from.y + 40, { steps: 8 });
  await page.mouse.up();
  const card = page.locator('[data-drop-confirm]');
  await expect(card).toContainText('Move 2 photos here?');
  await expect(card).toContainText('Bergen');
  await page.keyboard.press('Escape');
  await expect(card).toHaveCount(0);
  expect(Math.abs((await restingBox(stack(page))).x - box.x)).toBeLessThan(2);
  expect(writes).toEqual([]);
});

test('a group is dragged to a new spot as one', async ({ page }) => {
  const writes: LocationWrite[] = [];
  await openStack(page, writes);
  const box = (await stack(page).boundingBox())!;
  const from = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await expect(stack(page)).toHaveAttribute('data-dragging', '');
  await page.mouse.move(from.x + 220, from.y + 30, { steps: 10 });
  const pin = page.locator('[data-drag-pin]');
  await expect(pin).toBeVisible();
  const tip = (await pin.boundingBox())!;
  expect(Math.abs(tip.y + tip.height - (from.y + 30))).toBeLessThan(3);
  await page.mouse.up();
  await confirmDrop(page, 'Move');
  await expect.poll(() => writes.length).toBe(1);
  expect([...writes[0]!.ids].sort()).toEqual([STACK[0]!.id, STACK[1]!.id]);
});

test('a pasted map link places photos without a place search server', async ({ page }) => {
  const writes: LocationWrite[] = [];
  await installMocks(page, {
    assets: ASSETS,
    placeName: BERGEN,
    metadataPushConsented: true,
    onLocations: (items) => writes.push(pointWrite(items))
  });
  await page.goto('/photos');
  await pick(page, 'IMG_0005.ARW');
  await openBulkLocation(page);
  await chooseOnMap(page);

  const dialog = page.getByRole('dialog', { name: 'Set location' });
  const search = dialog.getByRole('textbox', { name: 'Search for a place' });
  await expect(search).toHaveAttribute('placeholder', 'Paste coordinates or a map link');
  await search.fill('https://www.google.com/maps/@60.3913,5.3221,15z');
  const go = dialog.getByRole('button', { name: /60\.3913° N, 5\.3221° E/ });
  await expect(go).toContainText('From the pasted map link');
  await search.press('Enter');
  await expect(
    dialog.getByRole('status').filter({ hasText: 'Bergen, Vestland, Norway' })
  ).toBeVisible();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();

  await expect(dialog).toHaveCount(0);
  expect(writes).toEqual([{ ids: [ASSETS[4]!.id], latitude: 60.3913, longitude: 5.3221 }]);
});
