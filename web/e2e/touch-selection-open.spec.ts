import { expect, test, type Page } from '@playwright/test';
import { bulkBar, loupePhoto, loupeToolbar, selectedNames, tile } from './browse';
import { datedAssets, dayShots, openTouchTimeline } from './timeline';
import { longPressUntil } from './touch';
import { appBar, tapTile } from './touchShell';

const ASSETS = datedAssets(dayShots('2026-10-31', 6, 'Bergen'));
const PICKED = 'IMG_0002.ARW';

test.use({ timezoneId: 'UTC' });

async function pickOne(page: Page): Promise<void> {
  await openTouchTimeline(page, { assets: ASSETS, metadataPushConsented: true });
  await longPressUntil(page, tile(page, PICKED), appBar(page).getByText('1 selected'));
}

test.describe('touch single selection', () => {
  test('@touch @phone View opens the picked photo in the loupe and keeps the selection', async ({
    page
  }) => {
    await pickOne(page);
    await expect(bulkBar(page).getByRole('link', { name: 'Edit selected' })).toHaveCount(0);

    await bulkBar(page).getByRole('button', { name: 'View selected' }).tap();
    await expect(loupePhoto(page, PICKED)).toBeVisible();
    await expect(page).toHaveURL(/\/photos$/);

    await loupeToolbar(page).getByRole('button', { name: /^Back/ }).tap();
    await expect(page.locator('[data-loupe-root]')).toHaveCount(0);
    await expect(appBar(page).getByText('1 selected')).toBeVisible();
    expect(await selectedNames(page)).toEqual([PICKED]);
  });

  test('@touch @phone system Back closes the loupe and keeps selecting', async ({ page }) => {
    await pickOne(page);
    await bulkBar(page).getByRole('button', { name: 'View selected' }).tap();
    await expect(loupePhoto(page, PICKED)).toBeVisible();

    await page.goBack();
    await expect(page.locator('[data-loupe-root]')).toHaveCount(0);
    await expect(appBar(page).getByText('1 selected')).toBeVisible();
    expect(await selectedNames(page)).toEqual([PICKED]);

    await page.goBack();
    await expect(appBar(page).getByText('1 selected')).toHaveCount(0);
    await expect(page).toHaveURL(/\/photos$/);
  });

  test('@touch system Back leaves Compare for the grid and keeps both picks', async ({ page }) => {
    await pickOne(page);
    await tapTile(page, 'IMG_0003.ARW');
    await expect(appBar(page).getByText('2 selected')).toBeVisible();
    await bulkBar(page).getByRole('button', { name: 'Compare selected', exact: true }).tap();
    await expect(page.locator('[data-loupe-root]')).toHaveCount(1);

    await page.goBack();
    await expect(page.locator('[data-loupe-root]')).toHaveCount(0);
    await expect(appBar(page).getByText('2 selected')).toBeVisible();
    expect(await selectedNames(page)).toEqual([PICKED, 'IMG_0003.ARW']);
  });

  test('@touch @tablet Back from Edit returns to the grid still selecting', async ({ page }) => {
    await pickOne(page);
    await expect(bulkBar(page).getByRole('button', { name: 'View selected' })).toBeVisible();

    await bulkBar(page).getByRole('link', { name: 'Edit selected' }).tap();
    await expect(page.locator('.editor-stage')).toHaveCount(1);

    await page.getByRole('button', { name: /^Back/ }).first().tap();
    await expect(page).toHaveURL(/\/photos$/);
    await expect(page.locator('.editor-stage')).toHaveCount(0);
    await expect(tile(page, PICKED)).toHaveAttribute('data-selected', 'true');
    await expect(appBar(page).getByText('1 selected')).toBeVisible();

    await page.goBack();
    await expect(appBar(page).getByText('1 selected')).toHaveCount(0);
    await expect(page).toHaveURL(/\/photos$/);
  });
});
