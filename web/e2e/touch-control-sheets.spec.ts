import { expect, test, type Locator, type Page } from '@playwright/test';
import { bulkBar, bulkCullBar, tile } from './browse';
import { datedAssets, dayShots, openTouchTimeline } from './timeline';
import { appBar, selectTwo, tapTile } from './touchShell';

const ASSETS = datedAssets([
  ...dayShots('2026-10-31', 10, 'Bergen'),
  ...dayShots('2026-10-30', 10, 'Ålesund')
]);

const MOCKS = { assets: ASSETS, metadataPushConsented: true };

test.use({ timezoneId: 'UTC' });

async function openLabelSheet(page: Page): Promise<Locator> {
  await bulkCullBar(page).getByRole('button', { name: 'Colour label', exact: true }).tap();
  const sheet = page.getByRole('dialog', { name: 'Colour label' });
  await expect(sheet).toBeVisible();
  await expect(sheet.getByRole('heading', { name: 'Colour label' })).toBeVisible();
  return sheet;
}

async function expectUnchanged(page: Page): Promise<void> {
  await expect(appBar(page)).toContainText('2 selected');
  await expect(bulkBar(page)).toBeVisible();
  await expect(bulkCullBar(page)).toBeVisible();
  await expect(tile(page, 'IMG_0003.ARW')).not.toHaveAttribute('data-selected');
  await expect(page.getByText(/^Updated \d+ (photos?|videos?|items?)$/)).toHaveCount(0);
}

test.describe('touch control sheets', { tag: ['@touch', '@phone'] }, () => {
  test('the Colour label sheet closes from its close button without assigning', async ({
    page
  }) => {
    await openTouchTimeline(page, MOCKS);
    await selectTwo(page);

    const sheet = await openLabelSheet(page);
    await expect(sheet.getByRole('button', { name: 'No label', exact: true })).toBeVisible();
    await sheet.getByRole('button', { name: 'Close', exact: true }).tap();

    await expect(sheet).toBeHidden();
    await expectUnchanged(page);
  });

  test('a tap outside the Colour label sheet closes it and leaves the tile alone', async ({
    page
  }) => {
    await openTouchTimeline(page, MOCKS);
    await selectTwo(page);

    const sheet = await openLabelSheet(page);
    const [box, sheetBox] = await Promise.all([
      tile(page, 'IMG_0003.ARW').boundingBox(),
      sheet.boundingBox()
    ]);
    expect((box?.y ?? 0) + (box?.height ?? 0) / 2).toBeLessThan(sheetBox?.y ?? 0);
    await tapTile(page, 'IMG_0003.ARW');

    await expect(sheet).toBeHidden();
    await expectUnchanged(page);
    await expect(page).toHaveURL(/\/photos$/);
  });

  test('Escape closes the Colour label sheet and keeps the selection', async ({ page }) => {
    await openTouchTimeline(page, MOCKS);
    await selectTwo(page);

    const sheet = await openLabelSheet(page);
    await page.keyboard.press('Escape');

    await expect(sheet).toBeHidden();
    await expectUnchanged(page);
  });
});
