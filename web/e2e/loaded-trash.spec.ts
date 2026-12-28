import { expect, test, type Locator, type Page } from '@playwright/test';
import { installMocks, json, numberedAssets } from './helpers';

const ASSETS = numberedAssets(3);

function tiles(page: Page): Locator {
  return page.getByRole('link', { name: /IMG_000\d/ });
}

for (const path of ['/folders?path=%2Fphotos', '/edited']) {
  test(`trashed photos leave ${path} and undo brings them back`, async ({ page }) => {
    await installMocks(page, { assets: ASSETS });
    await page.route('**/api/folders/assets**', (route) => route.fulfill(json(ASSETS)));
    await page.route('**/api/edits?**', (route) =>
      route.fulfill(
        json({
          items: ASSETS.map((asset) => ({
            id: asset.id,
            updated_at: '2026-12-22T10:00:00Z',
            asset
          }))
        })
      )
    );
    await page.goto(path);
    await expect(tiles(page)).toHaveCount(3);
    await page.getByRole('button', { name: 'Select', exact: true }).first().click();
    await page.keyboard.press('Delete');
    await page.getByRole('dialog').getByRole('button', { name: 'Move to trash' }).click();
    await expect(tiles(page)).toHaveCount(2);
    await page.getByRole('button', { name: 'Undo' }).click();
    await expect(tiles(page)).toHaveCount(3);
  });
}
