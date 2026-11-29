import { expect, test, type Locator, type Page } from '@playwright/test';
import { loupeToolbar, openBulkExport, pick, tile } from './browse';
import { unfoldExport } from './exportSections';
import { installMocks, numberedAssets, openLoupeFromGrid, type MockAssetSummary } from './helpers';
import { replacementName } from './replaceMocks';
import { open, tapTile } from './touchShell';

const ASSETS = numberedAssets(3) as [MockAssetSummary, MockAssetSummary, MockAssetSummary];
const [FIRST, SECOND, THIRD] = ASSETS;
const REPLACED = replacementName(SECOND.originalFileName);
const MOVED = `Uploaded ${REPLACED} to Immich; the original moved to the Immich trash`;
const EDITOR_URL = new RegExp(`/assets/${SECOND.id}\\?`);

function loupePhoto(page: Page, name: string): Locator {
  return page.locator('[data-loupe-root]').getByRole('img', { name, exact: true });
}

function movedToast(page: Page): Locator {
  return page
    .getByRole('status')
    .filter({ hasText: MOVED, has: page.getByRole('button', { name: 'Undo' }) });
}

function tileNames(page: Page): Promise<string[]> {
  return page
    .getByRole('main')
    .locator('[role="group"][data-name]')
    .evaluateAll((tiles) => tiles.map((el) => el.getAttribute('data-name') ?? ''));
}

async function openPhotos(page: Page): Promise<void> {
  await installMocks(page, { assets: ASSETS, replacingUploads: true });
  await page.goto('/photos');
  await expect(tile(page, SECOND.originalFileName)).toBeVisible();
}

async function replaceFromEditor(page: Page): Promise<void> {
  await expect(page).toHaveURL(EDITOR_URL);
  await page.getByRole('tab', { name: 'Export', exact: true }).click();
  await page.getByRole('radio', { name: 'To Immich' }).click();
  const panel = page.getByRole('tabpanel');
  await unfoldExport(panel);
  await panel.getByRole('checkbox', { name: 'Replace original' }).click();
  await panel.getByRole('button', { name: /Upload JPEG to Immich/ }).click();
}

async function editFromGrid(page: Page): Promise<void> {
  await page
    .locator(`[role="group"] a[aria-label="Edit"][href^="/assets/${SECOND.id}?"]`)
    .first()
    .evaluate((el) => (el as HTMLAnchorElement).click());
}

test('replacing a photo opened from the loupe returns to the loupe on the upload', async ({
  page
}) => {
  await openPhotos(page);
  await openLoupeFromGrid(page, 1);
  await expect(loupePhoto(page, SECOND.originalFileName)).toBeVisible();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await replaceFromEditor(page);

  await expect(page).toHaveURL(/\/photos$/);
  await expect(movedToast(page)).toBeVisible();
  await expect(loupePhoto(page, REPLACED)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-loupe-root]')).toHaveCount(0);
  await expect
    .poll(() => tileNames(page))
    .toEqual([FIRST.originalFileName, REPLACED, THIRD.originalFileName]);
  await page.goBack();
  await expect(page).toHaveURL('about:blank');
});

test('replacing a photo opened from the grid lands on the upload in the grid', async ({ page }) => {
  await openPhotos(page);
  await editFromGrid(page);
  await replaceFromEditor(page);

  await expect(page).toHaveURL(/\/photos$/);
  await expect(movedToast(page)).toBeVisible();
  await expect(page.locator('[data-loupe-root]')).toHaveCount(0);
  const landed = tile(page, REPLACED);
  await expect(landed).toBeVisible();
  await page.keyboard.press('ArrowRight');
  await expect(landed).toHaveAttribute('data-selected', 'true');
  expect(await tileNames(page)).toEqual([FIRST.originalFileName, REPLACED, THIRD.originalFileName]);
});

test('the loupe falls back to the next photo when the upload cannot be read', async ({ page }) => {
  await openPhotos(page);
  await openLoupeFromGrid(page, 1);
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await page.route('**/api/assets/summaries', (route) =>
    route.fulfill({ status: 500, body: '{}' })
  );
  await replaceFromEditor(page);

  await expect(page).toHaveURL(/\/photos$/);
  await expect(movedToast(page)).toBeVisible();
  await expect(loupePhoto(page, THIRD.originalFileName)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-loupe-root]')).toHaveCount(0);
});

test('the loupe falls back to the next photo when the view does not hold the upload', async ({
  page
}) => {
  await installMocks(page, {
    assets: ASSETS,
    replacingUploads: true,
    people: [{ id: 'person-ann', name: 'Ann', assetIds: ASSETS.map((asset) => asset.id) }]
  });
  await page.goto('/photos?person=person-ann');
  await expect(tile(page, SECOND.originalFileName)).toBeVisible();
  await openLoupeFromGrid(page, 1);
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await replaceFromEditor(page);

  await expect(page).toHaveURL(/\/photos\?person=person-ann$/);
  await expect(movedToast(page)).toBeVisible();
  await expect(loupePhoto(page, THIRD.originalFileName)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-loupe-root]')).toHaveCount(0);
  await expect
    .poll(() => tileNames(page))
    .toEqual([FIRST.originalFileName, THIRD.originalFileName]);
});

test('a bulk replace puts each upload in its original place', async ({ page }) => {
  await openPhotos(page);
  await pick(page, FIRST.originalFileName);
  await pick(page, THIRD.originalFileName);
  const dialog = await openBulkExport(page);
  await dialog.getByRole('radio', { name: 'To Immich' }).click();
  await unfoldExport(dialog);
  await dialog.getByRole('checkbox', { name: 'Replace original' }).click();
  await dialog.getByRole('button', { name: 'Export 2 to Immich' }).click();

  await expect(page.getByText('Moved 2 originals to the Immich trash')).toBeVisible();
  await expect
    .poll(() => tileNames(page))
    .toEqual([
      replacementName(FIRST.originalFileName),
      SECOND.originalFileName,
      replacementName(THIRD.originalFileName)
    ]);
});

async function replaceFromTouchLoupe(page: Page, actions: Locator): Promise<void> {
  await open(page, '/photos', { assets: ASSETS, replacingUploads: true });
  await tapTile(page, SECOND.originalFileName);
  const heading = loupeToolbar(page).getByRole('heading');
  await expect(heading).toHaveText(SECOND.originalFileName);
  const length = await page.evaluate(() => history.length);
  await actions.getByRole('button', { name: 'Edit', exact: true }).tap();
  await expect(page).toHaveURL(EDITOR_URL);
  await page.getByRole('button', { name: 'Share', exact: true }).tap();
  const sheet = page.getByRole('dialog', { name: 'Export', exact: true });
  await sheet.getByRole('radio', { name: 'Immich' }).tap();
  await sheet.getByRole('checkbox', { name: 'Replace original' }).tap();
  await sheet.getByRole('button', { name: /Upload JPEG to Immich/ }).tap();

  await expect(page).toHaveURL(/\/photos$/);
  await expect(movedToast(page)).toBeVisible();
  await expect(heading).toHaveText(REPLACED);
  expect(await page.evaluate(() => history.length)).toBe(length + 1);
  await page.goBack();
  await expect(page).toHaveURL('about:blank');
}

function cullBar(page: Page): Locator {
  return page.getByRole('navigation', { name: 'Photo actions' });
}

test.describe('replacing from the touch loupe on a phone', { tag: ['@touch', '@phone'] }, () => {
  test('returns to the loupe on the upload', async ({ page }) => {
    await replaceFromTouchLoupe(page, cullBar(page));
  });
});

test.describe(
  'replacing from the touch loupe in phone landscape',
  { tag: ['@touch', '@phone'] },
  () => {
    test.use({ viewport: { width: 915, height: 412 } });

    test('returns to the loupe on the upload', async ({ page }) => {
      await replaceFromTouchLoupe(page, cullBar(page));
    });
  }
);

test.describe('replacing from the touch loupe on a tablet', { tag: ['@touch', '@tablet'] }, () => {
  test('returns to the loupe on the upload', async ({ page }) => {
    await replaceFromTouchLoupe(page, loupeToolbar(page));
  });
});
