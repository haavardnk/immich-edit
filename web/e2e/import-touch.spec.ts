import { expect, test, type Page } from '@playwright/test';
import { settleAnimations } from './animations';
import { installMocks } from './helpers';
import { ImportMock, KNOWN, makeCard, openCard, PHOTOS, tile } from './importMocks';
import { pinch, swipe, tapCentre, touchDown, touchMoveTo, touchUp, type TouchPoint } from './touch';

async function centre(page: Page, name: string): Promise<TouchPoint> {
  const box = (await tile(page, name).boundingBox())!;
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

function wakeLocks(page: Page): Promise<number> {
  return page.evaluate(() => (window as unknown as { locks: number }).locks);
}

test('imports from the Library tab @touch @phone', async ({ page }, info) => {
  await page.addInitScript(() => {
    const seen = window as unknown as { locks: number };
    seen.locks = 0;
    Object.defineProperty(navigator, 'wakeLock', {
      value: {
        request: () => {
          seen.locks += 1;
          return Promise.resolve({ released: false, release: () => (seen.locks -= 1) });
        }
      }
    });
  });
  const { mock } = await openCard(page, info, { known: KNOWN });
  await expect(page.getByText('4 of 5 selected')).toBeVisible();
  await tile(page, 'IMG_0002.JPG').getByRole('button', { name: 'Leave out' }).tap();
  await page.getByRole('button', { name: 'Options' }).tap();
  const options = page.getByRole('dialog', { name: 'Import options' });
  await options.getByRole('button', { name: 'Add album…' }).tap();
  const albums = page.getByRole('dialog', { name: 'Add album…' });
  await albums.getByRole('option', { name: 'Lofoten 2026' }).tap();
  await expect(albums).toHaveCount(0);
  await options.getByRole('button', { name: 'Done' }).tap();
  await expect(options).toHaveCount(0);
  let hold = true;
  mock.answer = async () => {
    while (hold) await new Promise((resolve) => setTimeout(resolve, 50));
    return false;
  };
  await page.getByRole('button', { name: 'Import 3', exact: true }).tap();
  await expect(page.getByText('Keep immich-edit open while files are copied.')).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Copying now' })).toBeVisible();
  await expect.poll(() => wakeLocks(page)).toBe(1);
  hold = false;
  await expect(page.getByRole('heading', { name: 'Import finished' })).toBeVisible();
  await expect.poll(() => wakeLocks(page)).toBe(0);
  await expect(page.getByRole('link', { name: 'Open Lofoten 2026' })).toBeVisible();
  expect(mock.bodies[0]?.files).toHaveLength(3);
});

test('swipes, zooms and leaves out in the preview @touch', async ({ page }, info) => {
  await openCard(page, info);
  await tapCentre(page, tile(page, 'IMG_0001.JPG'));
  const preview = page.getByTestId('import-preview');
  const photo = preview.getByRole('button', { name: 'Zoom in' });
  await expect(preview.getByRole('img', { name: 'IMG_0001.JPG' })).toBeVisible();
  await settleAnimations(page);
  const box = (await photo.boundingBox())!;
  const middle = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  await swipe(page, { x: box.x + box.width * 0.8, y: middle.y }, { x: box.x + 20, y: middle.y });
  await expect(page.getByText('2 of 5', { exact: false }).first()).toBeVisible();
  await expect(preview.getByRole('img', { name: 'IMG_0002.JPG' })).toBeVisible();
  await page.getByRole('button', { name: /^Select(ed)?$/, pressed: true }).tap();
  await settleAnimations(page);
  await pinch(page, middle, 60, 260);
  await expect(preview.getByRole('button', { name: 'Zoom out' })).toBeVisible();
  await pinch(page, middle, 260, 40);
  await expect(photo).toBeVisible();
  await swipe(page, middle, { x: middle.x, y: middle.y + box.height * 0.45 });
  await expect(page.getByTestId('import-grid')).toBeVisible();
  await expect(page.getByText('4 of 5 selected')).toBeVisible();
});

test('goes from the preview to the grid with the Back gesture @touch @phone', async ({
  page
}, info) => {
  await openCard(page, info);
  await tapCentre(page, tile(page, 'IMG_0003.JPG'));
  await expect(page.getByRole('heading', { name: 'IMG_0003.JPG' })).toBeVisible();
  await expect.poll(() => page.evaluate(() => navigation.canGoBack)).toBe(true);
  await settleAnimations(page);
  await page.goBack();
  await expect(page.getByTestId('import-grid')).toBeVisible();
  await expect(page.getByText('5 of 5 selected')).toBeVisible();
  await page.getByRole('button', { name: 'Close' }).tap();
  await expect(page).toHaveURL(/\/library$/);
});

test('keeps the photos when an upright tablet is turned in the preview @touch @tablet', async ({
  page
}, info) => {
  await openCard(page, info);
  await tile(page, 'IMG_0002.JPG').getByRole('button', { name: 'Leave out' }).tap();
  await page.setViewportSize({ width: 820, height: 1180 });
  await expect(page.getByText('To your Immich library')).toBeVisible();
  await settleAnimations(page);
  await tapCentre(page, tile(page, 'IMG_0003.JPG'));
  await expect(page.getByRole('heading', { name: 'IMG_0003.JPG' })).toBeVisible();
  await page.setViewportSize({ width: 1180, height: 820 });
  await expect(page.getByRole('complementary', { name: 'Import options' })).toBeVisible();
  await expect(page.getByTestId('import-preview')).toBeVisible();
  await settleAnimations(page);
  await page.goBack();
  await expect(page.getByTestId('import-grid')).toBeVisible();
  await expect(page.getByText('4 of 5 selected')).toBeVisible();
});

test('continues an import with files from the photo library @touch', async ({ page }, info) => {
  const { mock, card } = await openCard(page, info);
  let refuse = true;
  mock.answer = async (route, position) => {
    if (!refuse || position === 0) return false;
    await route.abort();
    return true;
  };
  await page.getByRole('button', { name: 'Import 5', exact: true }).tap();
  await expect(page.getByText('Waiting for the server.')).toBeVisible();
  await page.getByRole('button', { name: 'Stop' }).tap();
  await expect(page.getByText('Copying stopped.')).toBeVisible();
  await page.getByRole('button', { name: 'Import more files' }).first().tap();
  refuse = false;
  await page.getByRole('button', { name: 'Continue' }).tap();
  const again = page.getByRole('dialog', { name: 'Choose the same files again' });
  const chooser = page.waitForEvent('filechooser');
  await again.getByRole('button', { name: 'Choose files' }).tap();
  await (await chooser).setFiles(PHOTOS.slice(0, 5).map(({ path }) => `${card}/${path}`));
  await expect(page.getByText('Your files are copied.')).toBeVisible();
});

test('leaves out a range by holding and dragging @touch', async ({ page }, info) => {
  await openCard(page, info);
  await expect(tile(page, 'IMG_0003.JPG').locator('img')).toBeVisible();
  await settleAnimations(page);
  const from = await centre(page, 'IMG_0001.JPG');
  const to = await centre(page, 'IMG_0003.JPG');
  await touchDown(page, from);
  await expect(page.getByText('4 of 5 selected')).toBeVisible();
  await touchMoveTo(page, { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 });
  await touchMoveTo(page, to);
  await expect(page.locator('[data-range-preview]')).toHaveCount(2);
  await touchUp(page);
  await expect(page.getByText('2 of 5 selected')).toBeVisible();
  await expect(page.getByTestId('import-preview')).toHaveCount(0);
});

test('filters and selects from the More sheet @touch', async ({ page }, info) => {
  await openCard(page, info, { known: KNOWN });
  const more = page.getByRole('button', { name: /show and select/i });
  const sheet = page.getByRole('dialog', { name: 'Show and select' });
  await more.tap();
  await sheet.getByRole('checkbox', { name: 'DCIM/101CANON' }).tap();
  await expect(tile(page, 'IMG_0004.JPG')).toHaveCount(0);
  await sheet.getByRole('button', { name: 'Select none' }).tap();
  await expect(sheet).toHaveCount(0);
  await expect(page.getByText('0 of 5 selected')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Import', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'Select day' }).tap();
  await expect(page.getByText('3 of 5 selected')).toBeVisible();
  await page.getByRole('radio', { name: 'All' }).tap();
  await more.tap();
  await sheet.getByRole('checkbox', { name: 'DCIM/101CANON' }).tap();
  await sheet.getByRole('button', { name: /21 December/ }).tap();
  await expect(sheet).toHaveCount(0);
  await expect(tile(page, 'IMG_0005.JPG').getByText('In Immich')).toBeVisible();
});

test('fits everything in one row in phone landscape @touch @phone', async ({ page }, info) => {
  await openCard(page, info, { room: 10 });
  const bar = page.locator('[data-app-bar]');
  const height = (await bar.boundingBox())!.height;
  await page.setViewportSize({ width: 740, height: 360 });
  await expect.poll(async () => (await bar.boundingBox())!.height).toBeLessThan(height);
  await expect(bar.getByRole('button', { name: 'Options' })).toBeInViewport({ ratio: 1 });
  await expect(bar.getByRole('button', { name: 'Import 5' })).toBeInViewport({ ratio: 1 });
  await expect(page.getByText('Not enough room in your Immich account.')).toBeInViewport();
});

test('imports chosen files on an iPhone @touch-smoke', async ({ page }, info) => {
  await installMocks(page);
  const mock = new ImportMock();
  await mock.install(page);
  await page.goto('/library');
  const card = info.outputPath('card');
  await makeCard(page, card, PHOTOS.slice(0, 2));
  await page.getByRole('link', { name: 'Import', exact: true }).tap();
  await expect(page.getByText('How it works on iPhone and iPad')).toBeVisible();
  const chooser = page.waitForEvent('filechooser');
  await page.getByRole('button', { name: 'Choose files' }).tap();
  await expect(page.getByText('Your device is copying what you chose.')).toBeVisible();
  await expect(page.getByText('0:02 since you opened the picker')).toBeVisible();
  const [first, second] = PHOTOS;
  await (await chooser).setFiles([`${card}/${first!.path}`, `${card}/${second!.path}`]);
  await expect(tile(page, 'IMG_0001.JPG').locator('img')).toBeVisible();
  await page.getByRole('button', { name: 'Import 2', exact: true }).tap();
  await expect(page.getByRole('heading', { name: 'Import finished' })).toBeVisible();
  await expect(page.getByText('Close this tab or the app to free the space')).toBeVisible();
  expect(mock.bodies[0]?.files).toHaveLength(2);
});
