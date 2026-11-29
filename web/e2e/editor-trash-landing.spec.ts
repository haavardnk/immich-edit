import { expect, test, type Locator, type Page } from '@playwright/test';
import { cullBar, editFromGrid, loupePhoto, loupeToolbar, tile, tileNames } from './browse';
import { installMocks, numberedAssets, openLoupeFromGrid, type MockAssetSummary } from './helpers';
import { open, tapTile } from './touchShell';

const ASSETS = numberedAssets(3) as [MockAssetSummary, MockAssetSummary, MockAssetSummary];
const [FIRST, SECOND, THIRD] = ASSETS;
const EDITOR_URL = new RegExp(`/assets/${SECOND.id}\\?`);

async function openPhotos(page: Page): Promise<void> {
  await installMocks(page, { assets: ASSETS });
  await page.goto('/photos');
  await expect(tile(page, SECOND.originalFileName)).toBeVisible();
}

async function trashFromEditor(page: Page): Promise<void> {
  await expect(page).toHaveURL(EDITOR_URL);
  await page.getByRole('button', { name: 'More editor actions' }).click();
  await page.getByRole('button', { name: 'Move to Immich trash' }).click();
  await page
    .getByRole('dialog', { name: 'Move to Immich trash' })
    .getByRole('button', { name: 'Move to trash' })
    .click();
}

test('trashing a photo opened from the loupe returns to the loupe on the next photo', async ({
  page
}) => {
  await openPhotos(page);
  await openLoupeFromGrid(page, 1);
  await expect(loupePhoto(page, SECOND.originalFileName)).toBeVisible();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await trashFromEditor(page);

  await expect(page).toHaveURL(/\/photos$/);
  await expect(loupePhoto(page, THIRD.originalFileName)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-loupe-root]')).toHaveCount(0);
  await expect
    .poll(() => tileNames(page))
    .toEqual([FIRST.originalFileName, THIRD.originalFileName]);
  await page.goBack();
  await expect(page).toHaveURL('about:blank');
});

test('trashing a photo opened from the grid lands on the next photo', async ({ page }) => {
  await openPhotos(page);
  await editFromGrid(page, SECOND.id);
  await trashFromEditor(page);

  await expect(page).toHaveURL(/\/photos$/);
  await expect(page.locator('[data-loupe-root]')).toHaveCount(0);
  const landed = tile(page, THIRD.originalFileName);
  await expect(landed).toBeVisible();
  await page.keyboard.press('ArrowRight');
  await expect(landed).toHaveAttribute('data-selected', 'true');
  expect(await tileNames(page)).toEqual([FIRST.originalFileName, THIRD.originalFileName]);
  await page.goBack();
  await expect(page).toHaveURL('about:blank');
});

async function trashFromTouchLoupe(page: Page, actions: Locator): Promise<void> {
  await open(page, '/photos', { assets: ASSETS });
  await tapTile(page, SECOND.originalFileName);
  const heading = loupeToolbar(page).getByRole('heading');
  await expect(heading).toHaveText(SECOND.originalFileName);
  const length = await page.evaluate(() => history.length);
  await actions.getByRole('button', { name: 'Edit', exact: true }).tap();
  await expect(page).toHaveURL(EDITOR_URL);
  await page.getByRole('button', { name: 'More editor actions' }).tap();
  await page.getByRole('button', { name: 'Move to Immich trash' }).tap();
  await page
    .getByRole('dialog', { name: 'Move to Immich trash' })
    .getByRole('button', { name: 'Move to trash' })
    .tap();

  await expect(page).toHaveURL(/\/photos$/);
  await expect(heading).toHaveText(THIRD.originalFileName);
  expect(await page.evaluate(() => history.length)).toBe(length + 1);
  await page.goBack();
  await expect(page).toHaveURL('about:blank');
}

test.describe('trashing from the touch editor on a phone', { tag: ['@touch', '@phone'] }, () => {
  test('returns to the loupe on the next photo', async ({ page }) => {
    await trashFromTouchLoupe(page, cullBar(page));
  });
});

test.describe(
  'trashing from the touch editor in phone landscape',
  { tag: ['@touch', '@phone'] },
  () => {
    test.use({ viewport: { width: 915, height: 412 } });

    test('returns to the loupe on the next photo', async ({ page }) => {
      await trashFromTouchLoupe(page, cullBar(page));
    });
  }
);

test.describe('trashing from the touch editor on a tablet', { tag: ['@touch', '@tablet'] }, () => {
  test('returns to the loupe on the next photo', async ({ page }) => {
    await trashFromTouchLoupe(page, loupeToolbar(page));
  });
});
