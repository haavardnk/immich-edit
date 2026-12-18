import { expect, test, type Locator, type Page } from '@playwright/test';
import { emulateHdrScreen } from './hdrScreen';
import {
  ASSET_EXIF,
  ASSET_ID,
  ASSET_SUMMARY,
  gotoAsset,
  installMocks,
  openLoupeFromGrid,
  type InstallOpts,
  type PreviewRequest
} from './helpers';
import { openTileLoupe } from './touch';

const SECOND_ID = '00000000-0000-0000-0000-000000000002';
const THIRD_ID = '00000000-0000-0000-0000-000000000003';
const ASSETS = [
  { ...ASSET_SUMMARY, originalFileName: 'IMG_4120.HEIC', exifInfo: ASSET_EXIF },
  { ...ASSET_SUMMARY, id: SECOND_ID, originalFileName: 'IMG_4121.HEIC', exifInfo: ASSET_EXIF },
  { ...ASSET_SUMMARY, id: THIRD_ID, originalFileName: 'IMG_4122.HEIC', exifInfo: ASSET_EXIF }
];
const GAIN_MAP = {
  source: { kind: 'gain_map', headroom_stops: 2.6 },
  enabled: true,
  headroom_stops: 2.6
};

function renderUrls(): { urls: URL[]; opts: InstallOpts } {
  const urls: URL[] = [];
  return { urls, opts: { onRenderUrl: (url) => urls.push(url) } };
}

function asked(urls: URL[], kind: 'preview' | 'edited-thumb'): URL[] {
  return urls.filter((url) => url.pathname.endsWith(`/${kind}`));
}

type LoupeOpts = { hdrScreen?: boolean; touch?: boolean };

async function openLoupe(
  page: Page,
  opts: InstallOpts,
  { hdrScreen = true, touch = false }: LoupeOpts = {}
): Promise<void> {
  if (hdrScreen) await emulateHdrScreen(page);
  await installMocks(page, { assets: ASSETS, previewHdr: GAIN_MAP, ...opts });
  await page.goto('/search?q=IMG');
  await expect(page.locator(`[role="group"] > a[href^="/assets/${ASSET_ID}?"]`)).toBeVisible();
  if (touch) await openTileLoupe(page, page.locator('[role="group"][data-name]').first());
  else await openLoupeFromGrid(page);
  await expect(page.getByRole('button', { name: /^Back/ })).toBeVisible();
}

function infoButton(page: Page): Locator {
  return page.getByRole('navigation', { name: 'Loupe toolbar' }).getByRole('button', {
    name: /^Info/
  });
}

test('the loupe shows an hdr file as hdr with its badge and info row', async ({ page }) => {
  const { urls, opts } = renderUrls();
  await openLoupe(page, opts);

  await expect(page.getByRole('img', { name: 'IMG_4120.HEIC' })).toBeVisible();
  await expect.poll(() => asked(urls, 'preview').at(-1)?.searchParams.get('hdr')).toBe('true');
  const rail = page.getByRole('navigation', { name: 'Photo actions' });
  await expect(rail.locator('[data-hdr-badge]')).toBeVisible();

  await infoButton(page).click();
  const panel = page.getByRole('complementary', { name: 'Info' });
  await expect(panel.getByTestId('info-hdr')).toHaveText('Gain map · +2.6 stops');

  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('img', { name: 'IMG_4121.HEIC' })).toBeVisible();
  await expect(rail.locator('[data-hdr-badge]')).toBeVisible();
});

test('an sdr screen asks for sdr and shows no badge but keeps the info row', async ({ page }) => {
  const { urls, opts } = renderUrls();
  await openLoupe(page, opts, { hdrScreen: false });

  await expect(page.getByRole('img', { name: 'IMG_4120.HEIC' })).toBeVisible();
  await expect.poll(() => asked(urls, 'preview').length).toBeGreaterThan(0);
  expect(asked(urls, 'preview').every((url) => !url.searchParams.has('hdr'))).toBe(true);
  await expect(page.locator('[data-hdr-badge]')).toHaveCount(0);

  await infoButton(page).click();
  await expect(
    page.getByRole('complementary', { name: 'Info' }).getByTestId('info-hdr')
  ).toHaveText('Gain map · +2.6 stops');
});

test('the clip warning drops the hdr badge', async ({ page }) => {
  await openLoupe(page, {});
  const rail = page.getByRole('navigation', { name: 'Photo actions' });
  await expect(rail.locator('[data-hdr-badge]')).toBeVisible();
  await page.keyboard.press('j');
  await expect(rail.locator('[data-hdr-badge]')).toHaveCount(0);
});

test('a photo without hdr has no badge and no info row', async ({ page }) => {
  await emulateHdrScreen(page);
  await installMocks(page, { assets: ASSETS });
  await page.goto('/search?q=IMG');
  await expect(page.locator(`[role="group"] > a[href^="/assets/${ASSET_ID}?"]`)).toBeVisible();
  await openLoupeFromGrid(page);
  await expect(page.getByRole('img', { name: 'IMG_4120.HEIC' })).toBeVisible();
  await infoButton(page).click();
  await expect(page.getByRole('complementary', { name: 'Info' })).toBeVisible();
  await expect(page.getByTestId('info-hdr')).toHaveCount(0);
  await expect(page.locator('[data-hdr-badge]')).toHaveCount(0);
});

test('each survey pane carries its own hdr badge', async ({ page }) => {
  await openLoupe(page, {});
  await page.keyboard.press('n');
  for (const name of ['IMG_4120.HEIC', 'IMG_4121.HEIC', 'IMG_4122.HEIC']) {
    await expect(page.getByRole('img', { name })).toBeVisible();
  }
  await expect(page.locator('[data-loupe-root] [data-hdr-badge]')).toHaveCount(3);
  await expect(
    page.getByRole('navigation', { name: 'Photo actions' }).locator('[data-hdr-badge]')
  ).toHaveCount(0);
});

test('edited tiles ask for hdr and show it limited on an hdr screen', async ({ page }) => {
  const { urls, opts } = renderUrls();
  await emulateHdrScreen(page);
  await installMocks(page, {
    assets: ASSETS,
    edits: [{ id: ASSET_ID, hash: 'h1', updated_at: '2026-12-01T00:00:00Z' }],
    ...opts
  });
  await page.goto('/search?q=IMG');
  const tile = page.locator(`[role="group"] > a[href^="/assets/${ASSET_ID}?"] img`);
  await expect(tile).toBeVisible();
  await expect.poll(() => asked(urls, 'edited-thumb').at(-1)?.searchParams.get('hdr')).toBe('true');
  expect(
    await tile.evaluate((img) => getComputedStyle(img).getPropertyValue('dynamic-range-limit'))
  ).toBe('constrained');
});

test('edited tiles stay sdr on an sdr screen', async ({ page }) => {
  const { urls, opts } = renderUrls();
  await installMocks(page, {
    assets: ASSETS,
    edits: [{ id: ASSET_ID, hash: 'h1', updated_at: '2026-12-01T00:00:00Z' }],
    ...opts
  });
  await page.goto('/search?q=IMG');
  await expect(page.locator(`[role="group"] > a[href^="/assets/${ASSET_ID}?"] img`)).toBeVisible();
  await expect.poll(() => asked(urls, 'edited-thumb').length).toBeGreaterThan(0);
  expect(asked(urls, 'edited-thumb').every((url) => !url.searchParams.has('hdr'))).toBe(true);
});

test('the viewer window asks for hdr and badges its frame', async ({ page, context }) => {
  const renders: PreviewRequest[] = [];
  await emulateHdrScreen(context);
  await installMocks(context, {
    previewHdr: GAIN_MAP,
    onPreview: (body) => {
      if (body.lane === 'viewer') renders.push(body);
    }
  });
  await gotoAsset(page);
  await expect(page.getByTestId('preview-image')).toBeVisible();
  await page.getByRole('button', { name: 'More editor actions' }).click();
  const [viewer] = await Promise.all([
    page.waitForEvent('popup'),
    page.getByRole('button', { name: 'Open viewer window' }).click()
  ]);
  await expect(viewer.getByTestId('viewer-image')).toBeVisible();
  await expect.poll(() => renders.at(-1)?.hdr).toBe(true);
  await expect(viewer.locator('[data-hdr-badge]')).toBeVisible();
});

test.describe('hdr in the touch loupe', { tag: '@touch' }, () => {
  test('the loupe badges an hdr frame', async ({ page }) => {
    await openLoupe(page, {}, { touch: true });
    await expect(page.getByRole('img', { name: 'IMG_4120.HEIC' })).toBeVisible();
    await expect(page.locator('[data-loupe-root] [data-hdr-badge]')).toBeVisible();
  });
});

test.describe('hdr in the phone landscape loupe', { tag: ['@touch', '@phone'] }, () => {
  test.use({ viewport: { width: 852, height: 393 } });

  test('the loupe badges an hdr frame', async ({ page }) => {
    await openLoupe(page, {}, { touch: true });
    await expect(page.getByRole('img', { name: 'IMG_4120.HEIC' })).toBeVisible();
    await expect(page.locator('[data-loupe-root] [data-hdr-badge]')).toBeVisible();
  });
});
