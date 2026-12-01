import { expect, test, type Locator, type Page } from '@playwright/test';
import { tile } from './browse';
import type { InstallOpts, MockAssetSummary } from './helpers';
import { savedPlace } from './placesMocks';
import { datedAssets, openTimeline } from './timeline';
import { openTileLoupe } from './touch';
import { open } from './touchShell';

const HYTTA = savedPlace('place-hytta', 'Hytta', {
  lat: 60.6289,
  lon: 6.4153,
  city: 'Voss',
  state: 'Vestland',
  country: 'Norway'
});

const VOSS = { city: 'Voss', state: 'Vestland', country: 'Norway' };
const BERGEN = { city: 'Bergen', state: 'Vestland', country: 'Norway' };

const ASSETS: MockAssetSummary[] = datedAssets([
  { at: '2026-10-31T12:00:00Z' },
  { at: '2026-10-31T11:00:00Z' }
]).map((asset, index) => ({
  ...asset,
  exifInfo: {
    ...asset.exifInfo,
    ...(index === 0
      ? { ...VOSS, latitude: HYTTA.lat + 40 / 111_195.08, longitude: HYTTA.lon }
      : { ...BERGEN, latitude: 60.39, longitude: 5.32 })
  }
}));

const NEAR = 'IMG_0001.ARW';
const FAR = 'IMG_0002.ARW';

const OPTS: InstallOpts = {
  assets: ASSETS,
  places: { saved: [HYTTA] },
  tileOverlay: { icons: [], details: ['place'] }
};

test.use({ timezoneId: 'UTC' });

async function showFullTiles(page: Page): Promise<void> {
  await page.addInitScript(() =>
    localStorage.setItem('immich-edit:browseView', JSON.stringify({ tileInfo: 'full' }))
  );
}

function subtitle(page: Page): Locator {
  return page.getByTestId('day-header').locator('[data-truncate]');
}

async function expectGridLabels(page: Page): Promise<void> {
  await expect(tile(page, NEAR).getByTestId('tile-name')).toHaveText('Hytta · 40 m');
  await expect(tile(page, FAR).getByTestId('tile-name')).toHaveText('Bergen, Vestland, Norway');
  await expect(subtitle(page)).toHaveText('Hytta · Voss, Bergen · 2');
  await expect(subtitle(page).locator('svg')).toHaveCount(1);
}

async function expectInfoLabel(info: Locator): Promise<void> {
  await expect(info.locator('[data-place-label]')).toHaveText(/^\s*Saved place\s*Hytta\s*· 40 m$/);
  await expect(info).toContainText('Voss, Vestland, Norway');
  await expect(info.locator('[data-place-circle]')).toHaveCount(1);
  await expect(info.locator('[data-place-mark]')).toHaveCount(1);
}

function infoButton(page: Page): Locator {
  return page.getByRole('navigation', { name: 'Loupe toolbar' }).getByRole('button', {
    name: /^Info/
  });
}

function infoSurface(page: Page): Locator {
  return page
    .getByRole('dialog', { name: 'Info' })
    .or(page.getByRole('complementary', { name: 'Info' }));
}

test('photos inside a saved place carry its name on the tile, day header and info', async ({
  page
}) => {
  await showFullTiles(page);
  await openTimeline(page, OPTS, 1000);
  await expectGridLabels(page);

  await openTileLoupe(page, tile(page, NEAR));
  await infoButton(page).click();
  await expectInfoLabel(page.getByRole('complementary', { name: 'Info' }));
});

test('a photo outside every saved place keeps its town', async ({ page }) => {
  await openTimeline(page, OPTS, 1000);
  await openTileLoupe(page, tile(page, FAR));
  await infoButton(page).click();
  const info = page.getByRole('complementary', { name: 'Info' });
  await expect(info.locator('[data-place-label]')).toHaveText('Bergen');
  await expect(info.locator('[data-place-mark]')).toHaveCount(0);
});

test.describe('saved place labels on touch', { tag: '@touch' }, () => {
  test('the grid and info sheet name the saved place', async ({ page }) => {
    await showFullTiles(page);
    await open(page, '/photos', OPTS);
    await expectGridLabels(page);

    await openTileLoupe(page, tile(page, NEAR));
    await infoButton(page).tap();
    await expectInfoLabel(infoSurface(page));
  });

  test('@phone the info names the saved place in landscape', async ({ page }) => {
    await page.setViewportSize({ width: 844, height: 390 });
    await open(page, '/photos', OPTS);
    await openTileLoupe(page, tile(page, NEAR));
    await infoButton(page).tap();
    await expectInfoLabel(infoSurface(page));
  });
});
