import { expect, test, type Locator, type Page } from '@playwright/test';
import { tile } from './browse';
import { emulateHdrScreen } from './hdrScreen';
import { ASSET_ID, ASSET_SUMMARY, installMocks, type InstallOpts } from './helpers';
import { open } from './touchShell';

const SDR_ID = '00000000-0000-0000-0000-000000000002';
const EDITED_ID = '00000000-0000-0000-0000-000000000003';
const HDR_FILE = 'IMG_4120.HEIC';
const SDR_FILE = 'IMG_4121.JPG';
const EDITED_FILE = 'IMG_4122.JPG';
const ASSETS = [
  { ...ASSET_SUMMARY, originalFileName: HDR_FILE },
  { ...ASSET_SUMMARY, id: SDR_ID, originalFileName: SDR_FILE },
  { ...ASSET_SUMMARY, id: EDITED_ID, originalFileName: EDITED_FILE }
];
const GRID: InstallOpts = { assets: ASSETS, hdrFiles: [ASSET_ID], edits: [] };

function thumb(page: Page, name: string): Locator {
  return tile(page, name).locator('img');
}

function src(image: Locator): Promise<string> {
  return image.evaluate((img: HTMLImageElement) => new URL(img.src).pathname);
}

function rangeLimit(image: Locator): Promise<string> {
  return image.evaluate((img) => getComputedStyle(img).getPropertyValue('dynamic-range-limit'));
}

function hdrListReads(page: Page): string[] {
  const seen: string[] = [];
  page.on('request', (request) => {
    if (new URL(request.url()).pathname === '/api/hdr-files') seen.push(request.url());
  });
  return seen;
}

function gridChoice(page: Page): Locator {
  return page.getByRole('radiogroup', { name: 'HDR in the grid' });
}

async function chooseGrid(page: Page, label: 'Limited' | 'Full' | 'Off'): Promise<void> {
  await page.goto('/settings/preferences#hdr-grid');
  await gridChoice(page).getByRole('radio', { name: label }).click();
  await expect(gridChoice(page).getByRole('radio', { name: label })).toBeChecked();
}

test('an unedited hdr file shows our hdr thumbnail, limited, on an hdr screen', async ({
  page
}) => {
  await emulateHdrScreen(page);
  await installMocks(page, GRID);
  await page.goto('/photos');
  await expect.poll(() => src(thumb(page, HDR_FILE))).toBe(`/api/assets/${ASSET_ID}/hdr-thumb`);
  expect(await thumb(page, HDR_FILE).evaluate((img: HTMLImageElement) => img.src)).toContain(
    'r=mock-l1'
  );
  expect(await src(thumb(page, SDR_FILE))).toBe(`/api/assets/${SDR_ID}/thumb`);
  expect(await rangeLimit(thumb(page, HDR_FILE))).toBe('constrained');
});

test('the grid setting picks limited, full or off on this device', async ({ page }) => {
  await emulateHdrScreen(page);
  await installMocks(page, GRID);
  await page.goto('/settings/preferences#hdr-grid');
  await expect(gridChoice(page).getByRole('radio', { name: 'Limited' })).toBeChecked();

  await chooseGrid(page, 'Full');
  await page.goto('/photos');
  await expect.poll(() => src(thumb(page, HDR_FILE))).toBe(`/api/assets/${ASSET_ID}/hdr-thumb`);
  expect(await rangeLimit(thumb(page, HDR_FILE))).not.toBe('constrained');

  await chooseGrid(page, 'Off');
  await page.reload();
  await expect(gridChoice(page).getByRole('radio', { name: 'Off' })).toBeChecked();
  await page.goto('/photos');
  await expect.poll(() => src(thumb(page, HDR_FILE))).toBe(`/api/assets/${ASSET_ID}/thumb`);
});

test('an sdr screen keeps immich thumbnails, reads no hdr list and says why', async ({ page }) => {
  await installMocks(page, GRID);
  const reads = hdrListReads(page);
  await page.goto('/photos');
  await expect.poll(() => src(thumb(page, HDR_FILE))).toBe(`/api/assets/${ASSET_ID}/thumb`);
  expect(reads).toEqual([]);
  await page.goto('/settings/preferences#hdr-grid');
  await expect(page.getByText('This screen shows SDR')).toBeVisible();
});

test('the hdr mark names every photo that shows hdr', async ({ page }) => {
  await installMocks(page, {
    ...GRID,
    edits: [
      { id: EDITED_ID, hash: 'h1', updated_at: '2026-12-01T00:00:00Z', hdr: true },
      { id: SDR_ID, hash: 'h2', updated_at: '2026-12-01T00:00:00Z', hdr: false }
    ],
    tileOverlay: { icons: ['hdr'], details: [] }
  });
  await page.goto('/photos');
  const mark = (name: string): Locator => tile(page, name).getByRole('img', { name: 'HDR photo' });
  await expect(mark(HDR_FILE)).toBeVisible();
  await expect(mark(EDITED_FILE)).toBeVisible();
  await expect(mark(SDR_FILE)).toHaveCount(0);

  await page.getByRole('button', { name: /^Thumbnail info: / }).click();
  const icons = page.locator('[data-popover-content]').getByRole('group', { name: 'Icons' });
  await icons.getByRole('checkbox', { name: 'HDR' }).click();
  await expect(mark(HDR_FILE)).toHaveCount(0);
});

test.describe('hdr in the touch grid', { tag: '@touch' }, () => {
  test('the grid shows hdr files and the setting sits in This device', async ({ page }) => {
    await emulateHdrScreen(page);
    await open(page, '/photos', GRID);
    await expect.poll(() => src(thumb(page, HDR_FILE))).toBe(`/api/assets/${ASSET_ID}/hdr-thumb`);
    await page.goto('/settings/preferences#hdr-grid');
    await gridChoice(page).getByRole('radio', { name: 'Off' }).tap();
    await expect(gridChoice(page).getByRole('radio', { name: 'Off' })).toBeChecked();
    await page.goto('/photos');
    await expect.poll(() => src(thumb(page, HDR_FILE))).toBe(`/api/assets/${ASSET_ID}/thumb`);
  });
});

test.describe('hdr in the phone landscape grid', { tag: ['@touch', '@phone'] }, () => {
  test.use({ viewport: { width: 852, height: 393 } });

  test('the grid shows hdr files', async ({ page }) => {
    await emulateHdrScreen(page);
    await open(page, '/photos', GRID);
    await expect.poll(() => src(thumb(page, HDR_FILE))).toBe(`/api/assets/${ASSET_ID}/hdr-thumb`);
    await expect.poll(() => src(thumb(page, SDR_FILE))).toBe(`/api/assets/${SDR_ID}/thumb`);
  });
});
