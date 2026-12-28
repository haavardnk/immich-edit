import { rename } from 'node:fs/promises';
import { expect, test, type Locator, type Page, type TestInfo } from '@playwright/test';
import { ASSET_SUMMARY, installMocks, json, numberedAssets } from './helpers';
import {
  chooseCard,
  ImportMock,
  makeCard,
  type CardPhoto,
  type ImportMockOptions
} from './importMocks';

const PHOTOS: CardPhoto[] = [
  { path: 'DCIM/100CANON/IMG_0001.JPG', taken: '2026-12-22T10:00:00', hue: 210, rating: 4 },
  { path: 'DCIM/100CANON/IMG_0002.JPG', taken: '2026-12-22T09:00:00', hue: 20 },
  {
    path: 'DCIM/100CANON/IMG_0003.JPG',
    taken: '2026-12-22T08:00:00',
    hue: 90,
    width: 800,
    height: 1200
  },
  { path: 'DCIM/101CANON/IMG_0004.JPG', taken: '2026-12-21T15:00:00', hue: 300 },
  { path: 'DCIM/101CANON/IMG_0005.JPG', taken: '2026-12-21T14:00:00', hue: 160 },
  { path: 'DCIM/101CANON/SOUND.WAV', taken: '2026-12-21T14:00:00' }
];

const KNOWN = { 'IMG_0005.JPG': { asset_id: 'known', trashed: false } };

function tile(page: Page, name: string): Locator {
  return page.getByTestId('import-grid').getByRole('group', { name });
}

async function openCard(
  page: Page,
  info: TestInfo,
  opts: ImportMockOptions = {},
  photos = PHOTOS
): Promise<{ mock: ImportMock; card: string }> {
  const mock = new ImportMock(opts);
  await installMocks(page, {
    albums: [{ id: 'album-1', albumName: 'Lofoten 2026', assetIds: [] }]
  });
  await mock.install(page);
  await page.goto('/photos');
  const card = info.outputPath('EOS_DIGITAL');
  await makeCard(page, card, photos);
  await page.getByRole('link', { name: 'Import' }).click();
  await chooseCard(page, card, 'Choose folder');
  await expect(page.getByText(/[1-9] of \d selected/)).toBeVisible();
  return { mock, card };
}

test('imports the new photos of a card into an album', async ({ page }, info) => {
  const { mock, card } = await openCard(page, info, { known: KNOWN });
  await expect(page.getByText('4 of 5 selected')).toBeVisible();
  await expect(page.getByRole('button', { name: 'In Immich 1' })).toBeVisible();
  await expect(page.getByText('1 file will not be imported.')).toBeVisible();
  await expect(tile(page, 'IMG_0001.JPG').locator('img')).toBeVisible();

  await page.getByRole('combobox', { name: 'Add album…' }).fill('Lofoten');
  await page.getByRole('option', { name: 'Lofoten 2026' }).click();
  await page.getByLabel('Creator').fill('Hanne Kristiansen');
  await tile(page, 'IMG_0002.JPG').getByRole('button', { name: 'Leave out' }).click();
  await page.getByRole('button', { name: 'Import 3', exact: true }).click();

  await expect(page.getByRole('heading', { name: 'Import finished' })).toBeVisible();
  await expect(page.getByText('Your files are copied.')).toBeVisible();
  await expect(tile(page, 'IMG_0001.JPG').getByRole('img', { name: 'Copied' })).toBeVisible();
  await expect(page.getByRole('link', { name: 'Open Lofoten 2026' })).toHaveAttribute(
    'href',
    '/albums/album-1'
  );
  const settled = mock.reads;
  await page.waitForTimeout(500);
  expect(mock.reads - settled).toBeLessThanOrEqual(1);
  const [body] = mock.bodies;
  expect(body?.name).toBe('EOS_DIGITAL');
  expect(body?.options).toMatchObject({
    album_ids: ['album-1'],
    pairs: 'stack',
    creator: 'Hanne Kristiansen',
    copyright: null
  });
  expect(body?.files).toHaveLength(3);
  expect(body?.files[0]).toMatchObject({
    path: 'DCIM/100CANON/IMG_0001.JPG',
    captured_at: '2026-12-22T10:00:00'
  });
  await page.getByRole('button', { name: 'Import more files' }).click();
  await expect(page.getByText('3 files imported to Immich')).toBeVisible();
  await page.getByRole('button', { name: 'Remove from Recent' }).click();
  await page.getByRole('button', { name: 'Remove', exact: true }).click();
  await expect(page.getByText('3 files imported to Immich')).toHaveCount(0);

  await chooseCard(page, card, 'Choose folder');
  await expect(page.getByText('4 of 5 selected')).toBeVisible();
  await expect(page.getByLabel('Creator')).toHaveValue('');
  await expect(page.getByRole('button', { name: 'Remove Lofoten 2026' })).toHaveCount(0);
});

test('filters by view, rating and folder', async ({ page }, info) => {
  await openCard(page, info, { known: KNOWN });
  await page.getByRole('button', { name: 'All 5' }).click();
  await expect(tile(page, 'IMG_0005.JPG').getByText('In Immich')).toBeVisible();
  await page.getByRole('radio', { name: '4 stars' }).click();
  await expect(page.getByText('1 of 5 selected')).toBeVisible();
  await expect(tile(page, 'IMG_0002.JPG')).toHaveCount(0);
  await page.getByRole('radio', { name: '4 stars' }).click();
  await page.getByRole('checkbox', { name: 'DCIM/100CANON' }).click();
  await expect(page.getByText('1 of 5 selected')).toBeVisible();
});

test('imports only the RAW of each pair', async ({ page }, info) => {
  const pairs = PHOTOS.slice(0, 2).flatMap((photo) => [
    photo,
    { ...photo, path: photo.path.replace('.JPG', '.CR3') }
  ]);
  const { mock } = await openCard(page, info, {}, pairs);
  await expect(tile(page, 'IMG_0001.CR3 + JPG')).toBeVisible();
  await page.getByRole('combobox', { name: 'RAW + JPEG' }).click();
  await page.getByRole('option', { name: 'RAW only' }).click();
  await expect(page.getByText('To your Immich library · 2 JPEG files left out')).toBeVisible();
  await expect(tile(page, 'IMG_0001.CR3')).toBeVisible();
  await page.getByRole('button', { name: 'Import 2', exact: true }).click();
  await expect(page.getByText('2 JPEG files left out, as you chose.')).toBeVisible();
  expect(mock.bodies[0]?.files).toHaveLength(2);
  expect(mock.bodies[0]?.options).toMatchObject({ pairs: 'raw' });
});

test('picks a range, a day and everything', async ({ page }, info) => {
  await openCard(page, info);
  await tile(page, 'IMG_0001.JPG').getByRole('button', { name: 'Leave out' }).click();
  await tile(page, 'IMG_0003.JPG')
    .getByRole('button', { name: 'Leave out' })
    .click({ modifiers: ['Shift'] });
  await expect(page.getByText('2 of 5 selected')).toBeVisible();
  await page.getByRole('button', { name: 'Select day' }).first().click();
  await expect(page.getByText('5 of 5 selected')).toBeVisible();
  await page.getByRole('button', { name: 'Select none' }).click();
  await expect(page.getByRole('button', { name: 'Import', exact: true })).toBeDisabled();
  await page.keyboard.press('ControlOrMeta+a');
  await expect(page.getByText('5 of 5 selected')).toBeVisible();
  await page.keyboard.press('ControlOrMeta+d');
  await expect(page.getByText('0 of 5 selected')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Select none' })).toBeDisabled();
});

test('shows what a shift-click would change before it does', async ({ page }, info) => {
  await openCard(page, info);
  const changing = page.locator('[data-range-preview]');
  await tile(page, 'IMG_0001.JPG').getByRole('button', { name: 'Leave out' }).click();
  await tile(page, 'IMG_0003.JPG').hover();
  await expect(changing).toHaveCount(0);
  await page.keyboard.down('Shift');
  await expect(changing).toHaveCount(2);
  await expect(page.getByText('4 of 5 selected')).toBeVisible();
  await page.keyboard.up('Shift');
  await expect(changing).toHaveCount(0);
});

test('shortens a shift range from the photo it started at', async ({ page }, info) => {
  await openCard(page, info);
  await page.getByRole('button', { name: 'Select none' }).click();
  await tile(page, 'IMG_0001.JPG').getByRole('button', { name: 'Select' }).click();
  await tile(page, 'IMG_0004.JPG').click({ modifiers: ['Shift'] });
  await expect(page.getByText('4 of 5 selected')).toBeVisible();
  await tile(page, 'IMG_0002.JPG').click({ modifiers: ['Shift'] });
  await expect(page.getByText('2 of 5 selected')).toBeVisible();
});

test('keeps the Import button on screen in a narrow window', async ({ page }, info) => {
  await page.addInitScript(() => {
    localStorage.setItem('immich-edit:importSource', JSON.stringify({ width: 400 }));
    localStorage.setItem('immich-edit:importOptions', JSON.stringify({ width: 520 }));
  });
  await openCard(page, info);
  await page.setViewportSize({ width: 820, height: 800 });
  const start = await page.getByRole('button', { name: 'Import 5', exact: true }).boundingBox();
  expect(start!.x + start!.width).toBeLessThanOrEqual(820);
  await expect(tile(page, 'IMG_0001.JPG')).toBeInViewport();
});

test('resizes both side panels and remembers it', async ({ page }, info) => {
  await openCard(page, info);
  const widths = () =>
    page.evaluate(() =>
      [...document.querySelectorAll('[data-testid=import-page] aside')].map((panel) =>
        Math.round(panel.getBoundingClientRect().width)
      )
    );
  expect(await widths()).toEqual([216, 288]);
  await page.getByRole('slider', { name: 'Resize source' }).press('ArrowRight');
  await page.getByRole('slider', { name: 'Resize import options' }).press('ArrowLeft');
  expect(await widths()).toEqual([232, 304]);
  const stored = await page.evaluate(() => localStorage.getItem('immich-edit:importOptions'));
  expect(stored).toContain('304');
});

test('goes through the card in the preview with the keyboard', async ({ page }, info) => {
  await openCard(page, info);
  await tile(page, 'IMG_0001.JPG')
    .getByRole('button', { name: 'IMG_0001.JPG', exact: true })
    .dblclick();
  const preview = page.getByTestId('import-preview');
  await expect(preview.getByText('1 of 5')).toBeVisible();
  await expect(preview.getByText('22 December 2026, 10:00 · Canon EOS R5')).toBeVisible();
  await page.keyboard.press('ArrowRight');
  await expect(preview.getByText('2 of 5')).toBeVisible();
  await page.keyboard.press('Space');
  await expect(page.getByText('4 of 5 selected')).toBeVisible();
  await preview.getByRole('button', { name: 'Zoom in' }).click();
  await expect(preview.getByRole('button', { name: 'Zoom out' })).toBeVisible();
  await page.keyboard.press('z');
  await expect(preview.getByRole('button', { name: 'Zoom in' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(tile(page, 'IMG_0002.JPG').getByRole('button', { name: 'Select' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page).toHaveURL(/\/photos$/);
});

test('waits for a new sign-in and keeps what was copied', async ({ page }, info) => {
  const { mock } = await openCard(page, info);
  let signedIn = false;
  mock.answer = async (route) => {
    if (signedIn) return false;
    await route.fulfill(json({ code: 'unauthorized', message: 'Sign in' }, 401));
    return true;
  };
  await page.getByRole('button', { name: 'Import 5', exact: true }).click();
  await expect(page.getByText('Sign in to continue.')).toBeVisible();
  await expect(page.getByRole('link', { name: 'Sign in' })).toHaveAttribute('target', '_blank');
  signedIn = true;
  await expect(page.getByText('Your files are copied.')).toBeVisible();
});

test('pauses, stops and continues an import', async ({ page }, info) => {
  const { mock, card } = await openCard(page, info);
  let refuse = true;
  mock.answer = async (route, position) => {
    if (!refuse || position === 0) return false;
    await route.abort();
    return true;
  };
  await page.getByRole('button', { name: 'Import 5', exact: true }).click();
  await expect(page.getByText('Waiting for the server.')).toBeVisible();
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByText('Copying stopped.')).toBeVisible();
  await page.getByRole('button', { name: 'Import more files' }).click();
  await expect(page.getByText('1 of 5 files copied')).toBeVisible();
  refuse = false;
  const sent = mock.chunks;
  await chooseCard(page, card, 'Continue');
  await expect(page.getByText('Your files are copied.')).toBeVisible();
  expect(mock.chunks - sent).toBe(4);
});

test('keeps copying while the rest of the app is used', async ({ page }, info) => {
  const { mock } = await openCard(page, info);
  let hold = true;
  mock.answer = async () => {
    while (hold) await new Promise((resolve) => setTimeout(resolve, 50));
    return false;
  };
  await page.getByRole('button', { name: 'Import 5', exact: true }).click();
  await expect(page.getByText('Keep this tab open while files are copied.')).toBeVisible();
  await page.getByRole('button', { name: 'Close' }).click();
  await expect(page).toHaveURL(/\/photos$/);
  hold = false;
  await expect.poll(() => mock.imports[0]?.finished_at).toBeTruthy();
});

test('comes back to an import Immich is still taking', async ({ page }, info) => {
  const { mock } = await openCard(page, info);
  mock.stuck = 'running';
  await page.getByRole('button', { name: 'Import 5', exact: true }).click();
  await expect(page.getByText('Your files are copied.')).toBeVisible();
  await expect(page.getByText('1 file Immich does not accept was not copied.')).toBeVisible();
  await page.getByRole('button', { name: 'Close' }).click();
  await expect(page).toHaveURL(/\/photos$/);
  await page.getByRole('link', { name: 'Import' }).click();
  await expect(page.getByText('Your files are copied.')).toBeVisible();
  await page.reload();
  await expect(page.getByText('5 files on the way to Immich')).toBeVisible();
});

test('sends the rest again after its job was cancelled', async ({ page }, info) => {
  const { mock } = await openCard(page, info);
  mock.stuck = 'cancelled';
  await page.getByRole('button', { name: 'Import 5', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Import stopped' })).toBeVisible();
  await expect(page.getByText('5 items not in Immich yet.')).toBeVisible();
  mock.stuck = null;
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect(page.getByRole('heading', { name: 'Import finished' })).toBeVisible();
  await expect(page.getByText('not in Immich yet')).toHaveCount(0);
});

test('dropping files on the grid opens Import', async ({ page }) => {
  await installMocks(page, { assets: [ASSET_SUMMARY] });
  await new ImportMock().install(page);
  await page.goto('/photos');
  const data = await page.evaluateHandle(() => {
    const transfer = new DataTransfer();
    transfer.items.add(new File(['photo'], 'IMG_0009.JPG', { type: 'image/jpeg' }));
    return transfer;
  });
  const main = page.getByRole('main');
  await main.dispatchEvent('dragover', { dataTransfer: data });
  await expect(page.getByText('Drop to import')).toBeVisible();
  await main.dispatchEvent('drop', { dataTransfer: data });
  await expect(page).toHaveURL(/\/import$/);
  await expect(page.getByText('1 of 1 selected')).toBeVisible();
  await expect(tile(page, 'IMG_0009.JPG')).toBeVisible();
});

test('refuses more than the Immich account has room for', async ({ page }, info) => {
  await openCard(page, info, { room: 10 });
  await expect(page.getByText('Not enough room in your Immich account.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Import 5', exact: true })).toBeDisabled();
});

test('saves an import preset', async ({ page }, info) => {
  await openCard(page, info);
  await page.getByRole('button', { name: 'Import preset: No preset' }).click();
  await page.getByRole('button', { name: 'Save as new preset…' }).click();
  await page.keyboard.type('Field trip');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: 'Import preset: Field trip' })).toBeVisible();
});

test('discards an unfinished import', async ({ page }, info) => {
  const { mock } = await openCard(page, info);
  mock.stuck = 'cancelled';
  await page.getByRole('button', { name: 'Import 5', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Import stopped' })).toBeVisible();
  await page.getByRole('button', { name: 'Import more files' }).click();
  await page.getByRole('button', { name: 'Discard' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Discard' }).click();
  await expect(page.getByText('5 files not in Immich yet')).toHaveCount(0);
  expect(mock.imports).toHaveLength(0);
});

test('a long album name leaves its remove button in reach', async ({ page }) => {
  const albumName = 'Bryllup/Bryllup Bergen Afterparty with a very long name';
  await installMocks(page, { albums: [{ id: 'album-1', albumName, assetIds: [] }] });
  await new ImportMock().install(page);
  await page.goto('/import');
  const chooser = page.waitForEvent('filechooser');
  await page.getByRole('button', { name: 'Choose files' }).click();
  await (
    await chooser
  ).setFiles([{ name: 'A.JPG', mimeType: 'image/jpeg', buffer: Buffer.from('a') }]);
  await page.getByRole('combobox', { name: 'Add album…' }).fill('Bryllup');
  await page.getByRole('option', { name: albumName }).click();
  const remove = page.getByRole('button', { name: `Remove ${albumName}` });
  const box = await remove.boundingBox();
  expect(box!.x + box!.width).toBeLessThanOrEqual(page.viewportSize()!.width);
  await remove.click();
  await expect(remove).toHaveCount(0);
});

test('photos trashed from an import leave its page', async ({ page }, info) => {
  await openCard(page, info);
  const imported = numberedAssets(5);
  await page.route('**/api/assets/summaries', (route) => route.fulfill(json(imported)));
  await page.getByRole('button', { name: 'Import 5', exact: true }).click();
  await page.getByRole('link', { name: 'Show photos' }).click();
  const photos = page.getByRole('link', { name: /IMG_000\d/ });
  await expect(photos).toHaveCount(5);
  await expect(
    page.getByRole('main').getByRole('link', { name: 'Import', exact: true })
  ).toBeVisible();
  await page.getByRole('button', { name: 'Select', exact: true }).first().click();
  await page.keyboard.press('Delete');
  await page.getByRole('dialog').getByRole('button', { name: 'Move to trash' }).click();
  await expect(photos).toHaveCount(4);
});

test('turns a sideways JPEG upright once', async ({ page }, info) => {
  const [first] = PHOTOS;
  await openCard(page, info, {}, [{ ...first!, hue: 0, orientation: 6 }]);
  const image = tile(page, 'IMG_0001.JPG').locator('img');
  await expect(image).toBeVisible();
  const seen = await image.evaluate(async (img: HTMLImageElement) => {
    await img.decode();
    const { naturalWidth: w, naturalHeight: h } = img;
    const context = new OffscreenCanvas(w, h).getContext('2d')!;
    context.drawImage(img, 0, 0);
    const at = (y: number) => [...context.getImageData(w * 0.45, h * y, 1, 1).data];
    return { portrait: h > w, top: at(1 / 12), bottom: at(11 / 12) };
  });
  expect(seen.portrait).toBe(true);
  expect(seen.top[0]).toBeGreaterThan(seen.top[2]! + 50);
  expect(seen.bottom[2]).toBeGreaterThan(seen.bottom[0]! + 50);
});

test('notices a disconnected drive and goes on when it is back', async ({ page }, info) => {
  const { card } = await openCard(page, info);
  const start = page.getByRole('button', { name: 'Import 5', exact: true });
  await expect(start).toBeEnabled();
  await rename(card, `${card}-gone`);
  const notice = page.getByText('The files can no longer be read.');
  await expect(notice).toBeVisible();
  await expect(start).toBeDisabled();
  await tile(page, 'IMG_0001.JPG').dblclick();
  const preview = page.getByTestId('import-preview');
  await page.keyboard.press('ArrowRight');
  await rename(`${card}-gone`, card);
  await expect(notice).toHaveCount(0);
  await expect(start).toBeEnabled();
  await expect(preview.getByRole('img', { name: 'IMG_0002.JPG' })).toBeVisible();
});

test('keeps the pair badge clear of the check mark on narrow tiles', async ({ page }, info) => {
  const [first] = PHOTOS;
  const jpeg = { ...first!, width: 800, height: 1200 };
  await openCard(page, info, {}, [jpeg, { ...jpeg, path: 'DCIM/100CANON/IMG_0001.CR3' }]);
  await page.getByRole('button', { name: 'Import 1', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Import finished' })).toBeVisible();
  await page.getByRole('button', { name: 'Thumbnail size S' }).click();
  await expect(page.getByTestId('grid-size-hud')).toHaveCount(0);
  const photo = tile(page, 'IMG_0001');
  const mark = (await photo.getByRole('img', { name: 'Copied' }).boundingBox())!;
  const badge = (await photo.getByText('RAW + JPEG').boundingBox())!;
  const around = (await photo.boundingBox())!;
  expect(badge.y).toBeGreaterThan(mark.y + mark.height);
  expect(badge.x).toBeGreaterThanOrEqual(around.x);
});
