import { expect, test, type Page } from '@playwright/test';
import { bulkBar, openBulkLocation, openTouchLocation, pick } from './browse';
import { asVideo, installMocks, type MockLocatedAsset } from './helpers';
import { BERGEN, type LocationWrite, PLACED, pointWrite } from './mapFixtures';
import { selectTwo } from './touchShell';

const COPIED = { lat: 60.3975, lon: 5.324, place: BERGEN };

async function openPhotos(
  page: Page,
  writes: LocationWrite[],
  assets: typeof PLACED = PLACED
): Promise<void> {
  await installMocks(page, {
    assets,
    placeName: BERGEN,
    metadataPushConsented: true,
    onLocations: (items) => writes.push(pointWrite(items))
  });
  await page.goto('/photos');
}

async function clearSelection(page: Page): Promise<void> {
  await bulkBar(page).getByRole('button', { name: 'Clear selection' }).click();
  await expect(bulkBar(page)).toHaveCount(0);
}

function locationMenu(page: Page) {
  return page.getByRole('group', { name: 'Location' });
}

test('a location copied from one photo pastes onto a selection', async ({ page }) => {
  const writes: LocationWrite[] = [];
  await openPhotos(page, writes);
  await pick(page, 'IMG_0002.ARW');
  await openBulkLocation(page);
  await expect(page.getByText('No location', { exact: true })).toBeVisible();
  await expect(locationMenu(page).getByRole('button')).toHaveText([
    'Choose on map…',
    'Geotag from track…'
  ]);
  await expect(locationMenu(page).getByRole('button', { name: 'Paste location' })).toHaveCount(0);
  await expect(locationMenu(page).getByRole('button', { name: 'Copy location' })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await clearSelection(page);

  await pick(page, 'IMG_0001.ARW');
  await page.keyboard.press('Alt+Shift+C');
  await expect(page.getByText('Copied Bergen')).toBeVisible();
  await clearSelection(page);

  await pick(page, 'IMG_0002.ARW');
  await pick(page, 'IMG_0004.ARW');
  await openBulkLocation(page);
  await expect(page.getByText('0 of 2 have a location', { exact: true })).toBeVisible();
  const paste = locationMenu(page).getByRole('button', { name: 'Paste location' });
  await expect(paste).toContainText('Bergen');
  await paste.click();

  await expect(page.getByText('Location set for 2 photos')).toBeVisible();
  expect(writes).toHaveLength(1);
  expect(writes[0]!.ids.sort()).toEqual([PLACED[1]!.id, PLACED[3]!.id].sort());
  expect(writes[0]).toMatchObject({ latitude: 60.3975, longitude: 5.324 });

  await page.keyboard.press('Alt+Shift+V');
  await expect.poll(() => writes.length).toBe(2);
});

test('a location copied from a photo pastes onto videos', async ({ page }) => {
  const writes: LocationWrite[] = [];
  const assets = PLACED.map((asset, index) => (index === 0 ? asset : asVideo(asset)));
  await openPhotos(page, writes, assets);
  await pick(page, 'IMG_0001.ARW');
  await page.keyboard.press('Alt+Shift+C');
  await expect(page.getByText('Copied Bergen')).toBeVisible();
  await clearSelection(page);

  await pick(page, 'CLIP_0002.MP4');
  await pick(page, 'CLIP_0004.MP4');
  await openBulkLocation(page);
  await expect(page.getByText('0 of 2 have a location', { exact: true })).toBeVisible();
  await locationMenu(page).getByRole('button', { name: 'Paste location' }).click();

  await expect(page.getByText('Location set for 2 videos')).toBeVisible();
  expect(writes).toHaveLength(1);
  expect(writes[0]!.ids.sort()).toEqual([PLACED[1]!.id, PLACED[3]!.id].sort());
});

test('a pasted location keeps the shown time of a photo without a time zone', async ({ page }) => {
  const items: MockLocatedAsset[] = [];
  const noon = '2026-07-15T12:00:00.000Z';
  const assets = PLACED.map((asset, index) =>
    index === 1 ? { ...asset, localDateTime: noon, exifInfo: { dateTimeOriginal: noon } } : asset
  );
  await page.addInitScript((copied) => {
    sessionStorage.setItem('immich-edit:copiedLocation', JSON.stringify(copied));
  }, COPIED);
  await installMocks(page, {
    assets,
    placeName: BERGEN,
    metadataPushConsented: true,
    onLocations: (written) => items.push(...written)
  });
  await page.goto('/photos');
  await pick(page, 'IMG_0002.ARW');
  await openBulkLocation(page);
  await locationMenu(page).getByRole('button', { name: 'Paste location' }).click();

  await expect(page.getByText('Location set', { exact: true })).toBeVisible();
  expect(items).toEqual([
    {
      id: PLACED[1]!.id,
      latitude: 60.3975,
      longitude: 5.324,
      minutes: -120,
      timeZone: 'Europe/Oslo'
    }
  ]);
});

test.describe('location on touch', { tag: '@touch' }, () => {
  test('the Location sheet pastes the location copied earlier in the session', async ({ page }) => {
    const writes: LocationWrite[] = [];
    await page.addInitScript((copied) => {
      sessionStorage.setItem('immich-edit:copiedLocation', JSON.stringify(copied));
    }, COPIED);
    await openPhotos(page, writes);
    await selectTwo(page);
    await openTouchLocation(page);
    const sheet = page.getByRole('dialog', { name: 'Location' });
    await expect(sheet.getByText('1 of 2 have a location', { exact: true })).toBeVisible();
    await expect(sheet.getByRole('button', { name: 'Copy location' })).toHaveCount(0);
    const paste = sheet.getByRole('button', { name: 'Paste location' });
    await expect(paste).toContainText('Bergen');
    await paste.tap();

    await expect(sheet).toHaveCount(0);
    await expect.poll(() => writes.length).toBe(1);
    expect(writes[0]!.ids.sort()).toEqual([PLACED[0]!.id, PLACED[1]!.id].sort());
  });
});
