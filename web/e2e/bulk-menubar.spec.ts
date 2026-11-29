import { expect, test, type Page } from '@playwright/test';
import { bulkBar, glideTo, openBulkEdits, openBulkOrganise, pick, tile } from './browse';
import { installMocks, numberedAssets } from './helpers';

function group(page: Page, name: string) {
  return page.getByRole('group', { name, exact: true });
}

async function selectTwo(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1440, height: 900 });
  await installMocks(page, { assets: numberedAssets(4), metadataPushConsented: true });
  await page.goto('/photos');
  await pick(page, 'IMG_0001.ARW');
  await pick(page, 'IMG_0002.ARW');
}

test('opening another menu closes the first even with a flyout open', async ({ page }) => {
  await selectTwo(page);
  const organise = await openBulkOrganise(page);
  await glideTo(page, organise.getByRole('button', { name: 'Albums…', exact: true }), 0.3);
  await expect(page.getByRole('textbox', { name: 'Search albums' })).toBeVisible();

  await bulkBar(page).getByRole('button', { name: 'Edits', exact: true }).click();
  await expect(group(page, 'Edits')).toBeVisible();
  await expect(organise).toHaveCount(0);
  await expect(page.getByRole('textbox', { name: 'Search albums' })).toHaveCount(0);
});

test('a click outside a flyout closes its menu too', async ({ page }) => {
  await selectTwo(page);
  const organise = await openBulkOrganise(page);
  await glideTo(page, organise.getByRole('button', { name: 'Tags…', exact: true }), 0.3);
  await expect(page.getByRole('textbox', { name: 'Search tags' })).toBeVisible();

  await page.mouse.click(700, 600);
  await expect(page.getByRole('textbox', { name: 'Search tags' })).toHaveCount(0);
  await expect(organise).toHaveCount(0);
  await expect(tile(page, 'IMG_0001.ARW')).toBeVisible();
});

test('hovering another menu switches to it while one is open', async ({ page }) => {
  await selectTwo(page);
  const bar = bulkBar(page);
  await glideTo(page, bar.getByRole('button', { name: 'Edits', exact: true }));
  await expect(group(page, 'Edits')).toHaveCount(0);

  const organise = await openBulkOrganise(page);
  await glideTo(page, bar.getByRole('button', { name: 'Metadata', exact: true }));
  await expect(group(page, 'Metadata')).toBeVisible();
  await expect(organise).toHaveCount(0);
  await expect(bar.getByRole('button', { name: 'Organise', exact: true })).toHaveAttribute(
    'aria-expanded',
    'false'
  );
});

test('arrow keys move between the menus', async ({ page }) => {
  await selectTwo(page);
  const edits = await openBulkEdits(page);
  await expect(edits.locator(':focus')).toHaveCount(1);
  const copies = edits.getByRole('button', { name: /^Create virtual copies/ });
  await copies.focus();
  await expect(copies).toBeFocused();
  await page.keyboard.press('ArrowRight');
  const metadata = group(page, 'Metadata');
  await expect(metadata).toBeVisible();
  await expect(edits).toHaveCount(0);
  await expect(metadata.locator(':focus')).toHaveCount(1);

  await page.keyboard.press('ArrowRight');
  await expect(group(page, 'Organise')).toBeVisible();
  await page.keyboard.press('ArrowLeft');
  await expect(metadata).toBeVisible();
  await page.keyboard.press('ArrowDown');
  await expect(bulkBar(page).getByText('2 selected')).toBeVisible();
});
