import { expect, test, type Page } from '@playwright/test';
import { settleAnimations, settledValue } from './animations';
import { ASSET_EXIF, ASSET_ID, ASSET_SUMMARY, installMocks, openLoupeFromGrid } from './helpers';
import type { MockAlbum } from './searchMocks';
import { openTileLoupe } from './touch';

const SECOND_ID = '00000000-0000-0000-0000-000000000002';
const PATH = '/library/2026/10/IMG_0001.ARW';

const PHOTO = {
  ...ASSET_SUMMARY,
  originalPath: PATH,
  exifInfo: {
    ...ASSET_EXIF,
    make: 'FUJIFILM',
    model: 'X-T5',
    lensModel: 'XF16-55mmF2.8 R LM WR',
    fNumber: 8,
    exposureTime: '0.004',
    iso: 160,
    focalLength: 23,
    fileSizeInByte: 54.2 * 1024 * 1024,
    city: 'Bergen',
    state: 'Vestland',
    country: 'Norway',
    latitude: 60.39,
    longitude: 5.32,
    description: 'Fløyen at dusk'
  }
};

const ASSETS = [
  PHOTO,
  { ...ASSET_SUMMARY, id: SECOND_ID, originalFileName: 'IMG_0002.ARW', exifInfo: ASSET_EXIF }
];

function albums(): MockAlbum[] {
  return [
    { id: 'album-bergen', albumName: 'Bergen 2026', assetIds: [ASSET_ID] },
    { id: 'album-autumn', albumName: 'Best of autumn', assetIds: [ASSET_ID, SECOND_ID] },
    { id: 'album-other', albumName: 'Elsewhere', assetIds: [SECOND_ID] }
  ];
}

async function openLoupe(page: Page, list: MockAlbum[] = albums()): Promise<void> {
  await installMocks(page, { assets: ASSETS, albums: list, metadataPushConsented: true });
  await page.goto('/search?q=IMG');
  await expect(page.locator(`[role="group"] > a[href^="/assets/${ASSET_ID}?"]`)).toBeVisible();
  await openTileLoupe(page, page.locator('[role="group"][data-name]').first());
  await expect(page.getByRole('button', { name: /^Back/ })).toBeVisible();
}

function infoButton(page: Page) {
  return page.getByRole('navigation', { name: 'Loupe toolbar' }).getByRole('button', {
    name: /^Info/
  });
}

async function pinOffset(page: Page): Promise<number> {
  const map = page.getByRole('region', { name: 'Map of Bergen' });
  const [area, pin] = await Promise.all([
    map.boundingBox(),
    map.locator('.maplibregl-marker').boundingBox()
  ]);
  if (!area || !pin) return Infinity;
  return Math.max(
    Math.abs(pin.x + pin.width / 2 - (area.x + area.width / 2)),
    Math.abs(pin.y + pin.height - (area.y + area.height / 2))
  );
}

test('the info panel docks beside the photo with its details', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await openLoupe(page);
  await infoButton(page).click();
  await expect(infoButton(page)).toHaveAttribute('aria-pressed', 'true');

  const panel = page.getByRole('complementary', { name: 'Info' });
  await expect(panel).toBeVisible();
  await expect(panel.getByRole('textbox', { name: 'Description' })).toHaveValue('Fløyen at dusk');
  for (const value of ['f/8', '1/250s', '160', '23mm', 'FUJIFILM X-T5', '54.2 MB · ARW']) {
    await expect(panel).toContainText(value);
  }
  await expect(panel).toContainText('Vestland, Norway');
  await expect(panel.getByRole('link', { name: 'Open Bergen on the map' })).toHaveAttribute(
    'href',
    `/map?at=60.39000,5.32000,15.00&photo=${ASSET_ID}`
  );
  await expect(panel.getByRole('region', { name: 'Map of Bergen' })).toBeVisible();
  await expect(panel.locator('.maplibregl-compact-show')).toHaveCount(0);
  const albums = panel.getByRole('list', { name: 'Albums with this photo' });
  await expect(albums.getByRole('listitem')).toHaveText([/Bergen 2026/, /Best of autumn/]);
  await expect(panel).toContainText(PATH);

  const box = await panel.boundingBox();
  const image = await page.getByRole('img', { name: 'IMG_0001.ARW' }).boundingBox();
  expect(box?.width).toBe(360);
  expect((image?.x ?? 0) + (image?.width ?? 0)).toBeLessThanOrEqual((box?.x ?? 0) + 1);

  await panel.getByRole('button', { name: 'Copy path' }).click();
  await expect(page.getByText('Copied the file path')).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(PATH);

  await panel.getByRole('button', { name: 'Close info' }).click();
  await expect(panel).toBeHidden();
  await expect(infoButton(page)).toHaveAttribute('aria-pressed', 'false');
});

test('the info panel follows the photo and stays open across loupe visits', async ({ page }) => {
  await openLoupe(page);
  await page.keyboard.press('i');
  const panel = page.getByRole('complementary', { name: 'Info' });
  await expect(panel).toContainText(PATH);

  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('img', { name: 'IMG_0002.ARW' })).toBeVisible();
  await expect(panel.getByRole('list', { name: 'Albums with this photo' })).toHaveText(
    /Best of autumn.*Elsewhere/
  );
  await expect(panel).not.toContainText('Vestland');

  await page.keyboard.press('Escape');
  await expect(panel).toBeHidden();
  await openLoupeFromGrid(page);
  await expect(page.getByRole('complementary', { name: 'Info' })).toBeVisible();
});

test('the info panel slides in and out', async ({ page }) => {
  await openLoupe(page);
  await page.evaluate(() => {
    const slides: number[] = [];
    Reflect.set(window, '__infoSlides', slides);
    const animate = Element.prototype.animate;
    Element.prototype.animate = function (...args: Parameters<Element['animate']>) {
      if (this.firstElementChild?.matches('aside[aria-label="Info"]')) slides.push(1);
      return animate.apply(this, args);
    };
  });
  const slides = () =>
    page.evaluate(() => (Reflect.get(window, '__infoSlides') as number[]).length);
  const panel = page.getByRole('complementary', { name: 'Info' });

  await page.keyboard.press('i');
  await expect(panel).toBeVisible();
  await expect.poll(slides).toBeGreaterThan(0);
  const opened = await slides();

  await page.keyboard.press('i');
  await expect(panel).toBeHidden();
  expect(await slides()).toBeGreaterThan(opened);
});

test('the mini map keeps the photo at its centre after the panel slides in', async ({ page }) => {
  await page.setViewportSize({ width: 1008, height: 631 });
  await openLoupe(page);
  await page.keyboard.press('i');
  await expect(page.getByRole('region', { name: 'Map of Bergen' })).toBeVisible();
  await expect.poll(() => pinOffset(page)).toBeLessThanOrEqual(2);
  await settleAnimations(page);
  expect(await settledValue(() => pinOffset(page))).toBeLessThanOrEqual(2);
});

test('the photo stays when the render for the narrower stage fails', async ({ page }) => {
  await openLoupe(page);
  const photo = page.getByRole('img', { name: 'IMG_0001.ARW' });
  await expect(photo).toHaveJSProperty('complete', true);
  const first = await photo.getAttribute('src');
  await page.route(`**/api/assets/${ASSET_ID}/preview?**`, (route) =>
    route
      .request()
      .url()
      .endsWith(first ?? '')
      ? route.fallback()
      : route.fulfill({ status: 409, body: 'superseded' })
  );
  const failed = page.waitForResponse(
    (res) => res.url().includes(`/api/assets/${ASSET_ID}/preview?`) && res.status() === 409
  );

  await infoButton(page).click();
  await failed;

  await expect(photo).toHaveAttribute('src', first ?? '');
  await expect(photo).toHaveJSProperty('complete', true);
  expect(await photo.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0);
});

test('the description saves on Enter and Escape only reverts it', async ({ page }) => {
  await openLoupe(page);
  await infoButton(page).click();
  const field = page
    .getByRole('complementary', { name: 'Info' })
    .getByRole('textbox', { name: 'Description' });

  await field.fill('Draft that goes away');
  await field.press('Escape');
  await expect(field).toHaveValue('Fløyen at dusk');
  await expect(page.getByRole('navigation', { name: 'Loupe toolbar' })).toBeVisible();

  const write = page.waitForRequest(
    (req) => req.method() === 'PUT' && req.url().endsWith(`/api/assets/${ASSET_ID}`)
  );
  await field.fill('Bryggen in the rain');
  await field.press('Enter');
  expect((await write).postDataJSON()).toEqual({ description: 'Bryggen in the rain' });
  await expect(field).not.toBeFocused();
  await expect(field).toHaveValue('Bryggen in the rain');
});

test('Add puts the photo in another album', async ({ page }) => {
  const list = albums();
  await openLoupe(page, list);
  const added: unknown[] = [];
  await page.route('**/api/albums/album-other/assets', async (route) => {
    added.push(route.request().postDataJSON());
    list[2]?.assetIds.push(ASSET_ID);
    await route.fulfill({ json: [{ id: ASSET_ID, success: true }] });
  });
  await infoButton(page).click();
  const panel = page.getByRole('complementary', { name: 'Info' });
  await expect(panel.getByRole('listitem')).toHaveCount(2);

  await panel.getByRole('button', { name: 'Add to album' }).click();
  await page.getByRole('option', { name: 'Elsewhere' }).click();

  await expect.poll(() => added).toEqual([{ ids: [ASSET_ID] }]);
  await expect(page.getByText('Added 1 photo to the album')).toBeVisible();
  await expect(panel.getByRole('listitem')).toHaveText([
    /Bergen 2026/,
    /Best of autumn/,
    /Elsewhere/
  ]);
});

test.describe('loupe info on touch', { tag: '@touch' }, () => {
  test('opens as a sheet on a phone', { tag: '@phone' }, async ({ page }) => {
    await openLoupe(page);
    await infoButton(page).tap();
    const sheet = page.getByRole('dialog', { name: 'Info' });
    await expect(sheet).toBeVisible();
    const photo = page.getByRole('img', { name: 'IMG_0001.ARW' }).first();
    await expect
      .poll(async () => {
        const [image, panel] = await Promise.all([photo.boundingBox(), sheet.boundingBox()]);
        return image && panel ? panel.y - (image.y + image.height) : -1;
      })
      .toBeGreaterThanOrEqual(-1);
    await expect(sheet).toContainText('FUJIFILM X-T5');
    await expect(sheet).toContainText('Bergen');
    await expect(page.getByRole('complementary', { name: 'Info' })).toHaveCount(0);

    await sheet.getByRole('button', { name: 'Close info' }).tap();
    await expect(sheet).toBeHidden();
    await expect(infoButton(page)).toHaveAttribute('aria-pressed', 'false');
  });

  test(
    'slides the sheet away when the Info toggle closes it',
    { tag: '@phone' },
    async ({ page }) => {
      await openLoupe(page);
      await infoButton(page).tap();
      const sheet = page.getByRole('dialog', { name: 'Info' });
      await expect(sheet).toBeVisible();
      await page.evaluate(() => {
        Reflect.set(window, '__sheetLeft', false);
        new MutationObserver(() => {
          if (document.querySelector('[data-leaving]')) Reflect.set(window, '__sheetLeft', true);
        }).observe(document.body, { subtree: true, attributes: true, childList: true });
      });

      await infoButton(page).tap();

      await expect(sheet).toBeHidden();
      expect(await page.evaluate(() => Reflect.get(window, '__sheetLeft'))).toBe(true);
    }
  );

  test('docks beside the photo on a tablet in landscape', { tag: '@tablet' }, async ({ page }) => {
    await openLoupe(page);
    await infoButton(page).tap();
    const panel = page.getByRole('complementary', { name: 'Info' });
    await expect(panel).toBeVisible();
    await expect(panel).toContainText('FUJIFILM X-T5');
    await expect(page.getByRole('dialog', { name: 'Info' })).toHaveCount(0);
    expect((await panel.boundingBox())?.width).toBe(360);
  });

  test('keeps the photo at the centre of the mini map', async ({ page }) => {
    await openLoupe(page);
    await infoButton(page).tap();
    await expect(page.getByRole('region', { name: 'Map of Bergen' })).toBeVisible();
    await expect.poll(() => pinOffset(page)).toBeLessThanOrEqual(2);
    await settleAnimations(page);
    expect(await settledValue(() => pinOffset(page))).toBeLessThanOrEqual(2);
  });
});
