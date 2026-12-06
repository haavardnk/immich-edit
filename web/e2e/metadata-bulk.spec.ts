import { expect, test, type Page } from '@playwright/test';
import { bulkBar, openBulkMetadata, openTouchMetadata, pick, tile } from './browse';
import { asVideo, installMocks, numberedAssets, type MockAssetSummary } from './helpers';
import { selectTwo } from './touchShell';

const PHOTOS = numberedAssets(3).map((asset, index) => ({
  ...asset,
  exifInfo: {
    description: ['Fløyen at dusk', 'Fløyen at dusk', null][index] ?? null,
    latitude: index === 0 ? 60.3975 : null,
    longitude: index === 0 ? 5.324 : null,
    city: index === 0 ? 'Bergen' : null,
    rating: index === 0 ? 4 : null
  }
}));

interface Write {
  path: string;
  body: Record<string, unknown>;
}

async function open(page: Page, assets: MockAssetSummary[] = PHOTOS): Promise<Write[]> {
  const writes: Write[] = [];
  page.on('request', (request) => {
    const path = new URL(request.url()).pathname;
    if (request.method() === 'PUT' && path.startsWith('/api/assets/')) {
      writes.push({ path, body: request.postDataJSON() as Record<string, unknown> });
    }
  });
  await installMocks(page, { assets, metadataPushConsented: true });
  await page.goto('/photos');
  await expect(tile(page, assets[0]!.originalFileName)).toBeVisible();
  return writes;
}

test('a description replaces mixed ones and Undo puts them back', async ({ page }) => {
  const writes = await open(page);
  for (const asset of PHOTOS) await pick(page, asset.originalFileName);
  const menu = await openBulkMetadata(page);
  await menu.getByRole('button', { name: 'Description…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Description' });
  const field = dialog.getByRole('textbox', { name: 'Description' });
  await expect(field).toHaveAttribute('placeholder', 'Mixed');
  await dialog.getByRole('button', { name: /^Fløyen at dusk/ }).click();
  await expect(field).toHaveValue('Fløyen at dusk');
  await dialog.getByRole('button', { name: 'Save' }).click();

  await expect(page.getByText('Changed the description of 1 photo')).toBeVisible();
  expect(writes).toEqual([
    { path: `/api/assets/${PHOTOS[2]!.id}`, body: { description: 'Fløyen at dusk' } }
  ]);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect.poll(() => writes.length).toBe(2);
  expect(writes[1]).toEqual({ path: `/api/assets/${PHOTOS[2]!.id}`, body: { description: '' } });
});

test('a long copied file name truncates before the paste label', async ({ page }) => {
  const long = 'DSCF_2026_11_29_evening_walk_0001.RAF';
  const assets = PHOTOS.map((asset, index) =>
    index === 0 ? { ...asset, originalFileName: long } : asset
  );
  await installMocks(page, { assets, metadataPushConsented: true });
  await page.goto('/photos');
  await pick(page, long);
  let menu = await openBulkMetadata(page);
  await menu.getByRole('button', { name: 'Copy metadata' }).click();
  await bulkBar(page).getByRole('button', { name: 'Clear selection' }).click();

  await pick(page, 'IMG_0002.ARW');
  menu = await openBulkMetadata(page);
  const paste = menu.getByRole('button', { name: 'Paste metadata…' });
  const clipped = (text: string) =>
    paste.getByText(text, { exact: true }).evaluate((node) => node.scrollWidth > node.clientWidth);
  await expect(paste).toContainText(long);
  expect(await clipped('Paste metadata…')).toBe(false);
  expect(await clipped(long)).toBe(true);
});

test('metadata copied from one photo pastes the chosen fields onto others', async ({ page }) => {
  const writes = await open(page);
  await pick(page, 'IMG_0001.ARW');
  let menu = await openBulkMetadata(page);
  await expect(menu.getByRole('button', { name: 'Paste metadata…' })).toHaveCount(0);
  await menu.getByRole('button', { name: 'Copy metadata' }).click();
  await expect(page.getByText('Copied the metadata of IMG_0001.ARW')).toBeVisible();
  await bulkBar(page).getByRole('button', { name: 'Clear selection' }).click();

  await pick(page, 'IMG_0002.ARW');
  await pick(page, 'IMG_0003.ARW');
  menu = await openBulkMetadata(page);
  await expect(menu.getByRole('button', { name: 'Copy metadata' })).toHaveCount(0);
  const paste = menu.getByRole('button', { name: 'Paste metadata…' });
  await expect(paste).toContainText('IMG_0001.ARW');
  await paste.click();
  const dialog = page.getByRole('dialog', { name: 'Paste metadata' });
  const fields = dialog.getByRole('group', { name: 'Fields to paste' });
  await expect(fields.getByRole('checkbox')).toHaveCount(3);
  await expect(fields.getByRole('checkbox', { name: 'Tags' })).toHaveCount(0);
  await expect(fields.locator('label')).toHaveText(['Description', 'Location', 'Rating']);
  await expect(fields).toContainText('Bergen');
  await dialog.getByRole('checkbox', { name: 'Rating' }).check();
  await dialog.getByRole('button', { name: 'Paste', exact: true }).click();

  await expect(dialog).toHaveCount(0);
  await expect
    .poll(() => writes.filter((write) => write.path === `/api/assets/${PHOTOS[2]!.id}`).length)
    .toBe(2);
  expect(writes).toContainEqual({
    path: `/api/assets/${PHOTOS[2]!.id}`,
    body: { description: 'Fløyen at dusk' }
  });
  expect(writes).toContainEqual({ path: `/api/assets/${PHOTOS[1]!.id}`, body: { rating: 4 } });
  expect(writes.some((write) => write.path === '/api/assets/locations')).toBe(true);
});

test('metadata copied from a video pastes onto a photo and a video', async ({ page }) => {
  const assets = PHOTOS.map((asset, index) => (index === 1 ? asset : asVideo(asset)));
  const writes = await open(page, assets);
  await pick(page, 'CLIP_0001.MP4');
  let menu = await openBulkMetadata(page);
  await menu.getByRole('button', { name: 'Copy metadata' }).click();
  await expect(page.getByText('Copied the metadata of CLIP_0001.MP4')).toBeVisible();
  await bulkBar(page).getByRole('button', { name: 'Clear selection' }).click();

  await pick(page, 'IMG_0002.ARW');
  await pick(page, 'CLIP_0003.MP4');
  menu = await openBulkMetadata(page);
  await menu.getByRole('button', { name: 'Paste metadata…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Paste metadata' });
  await expect(dialog).toContainText('2 items');
  await dialog.getByRole('checkbox', { name: 'Rating' }).check();
  await dialog.getByRole('button', { name: 'Paste', exact: true }).click();

  await expect(dialog).toHaveCount(0);
  await expect
    .poll(() => writes.filter((write) => write.path === `/api/assets/${PHOTOS[2]!.id}`).length)
    .toBe(2);
  expect(writes).toContainEqual({
    path: `/api/assets/${PHOTOS[2]!.id}`,
    body: { description: 'Fløyen at dusk' }
  });
  expect(writes).toContainEqual({ path: `/api/assets/${PHOTOS[1]!.id}`, body: { rating: 4 } });
  expect(writes.some((write) => write.path === '/api/assets/locations')).toBe(true);
});

test.describe('metadata on touch', { tag: '@touch' }, () => {
  test('the Metadata sheet opens the description sheet', async ({ page }) => {
    const writes = await open(page);
    await page.goto('/photos');
    await selectTwo(page);
    const sheet = await openTouchMetadata(page);
    await expect(sheet.getByRole('button', { name: 'Copy metadata' })).toHaveCount(0);
    await expect(sheet.getByRole('button', { name: 'Paste metadata…' })).toHaveCount(0);
    await sheet.getByRole('button', { name: 'Description…' }).tap();
    const dialog = page.getByRole('dialog', { name: 'Description' });
    await dialog.getByRole('textbox', { name: 'Description' }).fill('Bryggen');
    await dialog.getByRole('button', { name: 'Save' }).tap();
    await expect.poll(() => writes.length).toBe(2);
  });
});
