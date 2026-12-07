import { expect, test, type Page } from '@playwright/test';
import { restingBox } from './animations';
import { openBulkLocation, openTouchLocation, pick } from './browse';
import { installMocks } from './helpers';
import { BERGEN, PLACED, PLACED_MARKERS, chooseOnMap, markers } from './mapFixtures';
import { openTileLoupe } from './touch';
import { selectTwo } from './touchShell';

type Located = { id: string; latitude: number; longitude: number };

test('the location picker removes a location and Undo puts it back', async ({ page }) => {
  const removed: string[][] = [];
  const restored: Located[] = [];
  await installMocks(page, {
    assets: PLACED,
    mapMarkers: PLACED_MARKERS,
    placeName: BERGEN,
    metadataPushConsented: true,
    onLocationRemoved: (ids) => removed.push(ids),
    onLocations: (items) => restored.push(...items)
  });
  await page.goto('/map');
  await expect(markers(page)).toHaveCount(2);
  const panel = page.getByRole('complementary', { name: 'Photos in view' });
  await panel.getByRole('radio', { name: 'No location' }).click();
  await expect(panel).toContainText('2 photos without location');
  await panel.getByRole('radio', { name: 'In view' }).click();
  const tile = panel.locator('[role="group"][data-name="IMG_0001.ARW"]');
  await tile.hover();
  await tile.getByRole('button', { name: 'Select', exact: true }).click();
  await openBulkLocation(page);
  await chooseOnMap(page);

  const dialog = page.getByRole('dialog', { name: 'Edit location' });
  await dialog.getByRole('button', { name: 'Remove location' }).click();
  await expect(dialog).toHaveCount(0);
  expect(removed).toEqual([[PLACED[0]!.id]]);
  await expect(markers(page)).toHaveCount(1);
  await expect(page.locator(`[data-map-photo="${PLACED[0]!.id}"]`)).toHaveCount(0);
  await panel.getByRole('radio', { name: 'No location' }).click();
  await expect(panel).toContainText('3 photos without location');
  await panel.getByRole('radio', { name: 'In view' }).click();

  const toast = page.getByRole('status').filter({ hasText: 'Location removed' });
  await toast.getByRole('button', { name: 'Undo' }).click();
  await expect
    .poll(() => restored)
    .toEqual([{ id: PLACED[0]!.id, latitude: 60.3975, longitude: 5.324 }]);
  await expect(markers(page)).toHaveCount(2);
});

test('photos without a location offer no removal', async ({ page }) => {
  await installMocks(page, { assets: PLACED, metadataPushConsented: true });
  await page.goto('/photos');
  await pick(page, 'IMG_0002.ARW');
  await openBulkLocation(page);
  await chooseOnMap(page);
  const dialog = page.getByRole('dialog', { name: 'Set location' });
  await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Remove location' })).toHaveCount(0);
});

async function removeOnTouch(page: Page): Promise<void> {
  const removed: string[][] = [];
  await installMocks(page, {
    assets: PLACED,
    placeName: BERGEN,
    metadataPushConsented: true,
    onLocationRemoved: (ids) => removed.push(ids)
  });
  await page.goto('/photos');
  await selectTwo(page);
  const sheet = await openTouchLocation(page);
  await sheet.getByRole('button', { name: 'Choose on map…' }).tap();
  const dialog = page.getByRole('dialog', { name: 'Set location' });
  await expect(dialog).toContainText('1 of them has a location');
  const remove = dialog.getByRole('button', { name: 'Remove location' });
  const box = await restingBox(remove);
  expect(Math.min(box.width, box.height)).toBeGreaterThanOrEqual(44);
  await remove.tap();
  await expect(dialog).toHaveCount(0);
  expect(removed).toEqual([[PLACED[0]!.id]]);
  await expect(page.getByRole('status').filter({ hasText: 'Location removed' })).toBeVisible();
}

test.describe('removing a location on touch', { tag: '@touch' }, () => {
  test('the picker sheet removes the location of a selection', async ({ page }) => {
    await removeOnTouch(page);
  });
});

test.describe('removing a location in phone landscape', { tag: ['@touch', '@phone'] }, () => {
  test.use({ viewport: { width: 915, height: 412 } });

  test('the picker sheet removes the location of a selection', async ({ page }) => {
    await removeOnTouch(page);
  });
});

async function openPlaceInfo(page: Page, removed: string[][], restored: Located[] = []) {
  await installMocks(page, {
    assets: PLACED,
    placeName: BERGEN,
    metadataPushConsented: true,
    onLocationRemoved: (ids) => removed.push(ids),
    onLocations: (items) => restored.push(...items)
  });
  await page.goto('/photos');
  await openTileLoupe(page, page.locator('[role="group"][data-name="IMG_0001.ARW"]'));
  const toggle = page
    .getByRole('navigation', { name: 'Loupe toolbar' })
    .getByRole('button', { name: /^Info/ });
  const touch = (await page.locator('html').getAttribute('data-layout')) === 'touch';
  await (touch ? toggle.tap() : toggle.click());
  const info = page
    .getByRole('complementary', { name: 'Info' })
    .or(page.getByRole('dialog', { name: 'Info' }));
  await expect(info.getByRole('button', { name: 'Edit location' })).toBeVisible();
  return info;
}

test('the info panel removes the location and Undo puts it back', async ({ page }) => {
  const removed: string[][] = [];
  const restored: Located[] = [];
  const info = await openPlaceInfo(page, removed, restored);
  await info.getByRole('button', { name: 'Remove location' }).click();
  await expect.poll(() => removed).toEqual([[PLACED[0]!.id]]);
  await expect(info.getByRole('button', { name: 'Set location' })).toBeFocused();
  await expect(info.getByRole('button', { name: 'Set location' })).toBeVisible();
  await expect(info.getByRole('button', { name: 'Remove location' })).toHaveCount(0);
  await expect(info.getByRole('button', { name: 'Copy location' })).toHaveCount(0);

  const toast = page.getByRole('status').filter({ hasText: 'Location removed' });
  await toast.getByRole('button', { name: 'Undo' }).click();
  await expect
    .poll(() => restored)
    .toEqual([{ id: PLACED[0]!.id, latitude: 60.3975, longitude: 5.324 }]);
  await expect(info.getByRole('button', { name: 'Edit location' })).toBeVisible();
});

test.describe('removing a location from the info sheet', { tag: '@touch' }, () => {
  test('the place section removes the location', async ({ page }) => {
    const removed: string[][] = [];
    const info = await openPlaceInfo(page, removed);
    const remove = info.getByRole('button', { name: 'Remove location' });
    const box = await restingBox(remove);
    expect(Math.min(box.width, box.height)).toBeGreaterThanOrEqual(44);
    await remove.tap();
    await expect.poll(() => removed).toEqual([[PLACED[0]!.id]]);
    await expect(info.getByRole('button', { name: 'Set location' })).toBeVisible();
  });
});
