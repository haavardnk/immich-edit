import { expect, test } from '@playwright/test';
import { ASSET_SUMMARY, focusRingClipped, installMocks, json, numberedAssets } from './helpers';

const GRID_ASSETS = numberedAssets(10, {
  exifInfo: { exifImageWidth: 6000, exifImageHeight: 4000 }
});

test('grid tiles and counts are readable by assistive tech', async ({ page }) => {
  await installMocks(page, {
    assets: [{ ...ASSET_SUMMARY, isFavorite: true }]
  });

  await page.goto('/photos');
  await expect(page.getByText('1 item', { exact: true })).toBeVisible();

  await expect(page.getByRole('link', { name: ASSET_SUMMARY.originalFileName })).toBeVisible();
  await expect(page.getByRole('img', { name: 'Favorite' })).toBeVisible();

  await page.getByRole('button', { name: 'Select', exact: true }).click();
  await expect(page.getByText('1 selected')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Deselect', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true'
  );
});

test('shift+b moves focus to the first selection action, not Clear selection', async ({ page }) => {
  await installMocks(page, { assets: GRID_ASSETS.slice(0, 3) });
  await page.goto('/photos');

  for (const name of ['IMG_0001.ARW', 'IMG_0002.ARW']) {
    await page.locator(`[data-name="${name}"]`).getByRole('button', { name: 'Select' }).click();
  }
  await expect(page.getByText('2 selected')).toBeVisible();
  await page.locator('[data-name="IMG_0002.ARW"]').focus();
  await page.keyboard.press('Shift+b');

  const toolbar = page.getByRole('toolbar', { name: 'Selection actions' });
  await expect.poll(() => toolbar.evaluate((el) => el.contains(document.activeElement))).toBe(true);
  await expect(toolbar.getByRole('button', { name: 'Organise', exact: true })).toBeFocused();
  expect(await focusRingClipped(page.locator(':focus'))).toBe('');
});

test('grid selection previews and commits a shift range', async ({ page }) => {
  await installMocks(page, { assets: GRID_ASSETS.slice(0, 3) });
  await page.goto('/photos');

  const firstTile = page.locator('[data-name="IMG_0001.ARW"]');
  const secondTile = page.locator('[data-name="IMG_0002.ARW"]');
  const thirdTile = page.locator('[data-name="IMG_0003.ARW"]');
  const firstSelector = firstTile.getByRole('button', { name: 'Select', exact: true });

  await expect(firstSelector).toHaveCSS('opacity', '0');
  await firstTile.hover();
  await expect(firstSelector).toHaveCSS('opacity', '1');
  await expect(firstSelector).toHaveCSS('width', '24px');
  await expect(firstSelector).toHaveCSS('height', '24px');

  await firstSelector.click();
  await expect(firstTile).toHaveAttribute('data-selected', 'true');
  await expect(firstTile.locator('> a')).toHaveCSS('padding', '8px');
  await expect(firstTile.locator('img')).toHaveCSS('transform', 'none');

  await page.keyboard.down('Shift');
  await thirdTile.hover();
  await expect(secondTile).toHaveAttribute('data-range-preview', 'true');
  await expect(thirdTile).toHaveAttribute('data-range-preview', 'true');
  await expect(page.getByText('1 selected')).toBeVisible();

  await thirdTile.getByRole('button', { name: 'Select', exact: true }).click();
  await page.keyboard.up('Shift');
  await expect(page.getByText('3 selected')).toBeVisible();
  await expect(secondTile).toHaveAttribute('data-selected', 'true');
  await expect(thirdTile).toHaveAttribute('data-selected', 'true');
  await expect(page.locator('[data-range-preview="true"]')).toHaveCount(0);
});

test('two picks offer compare and more offer a survey of the first that fit', async ({ page }) => {
  await installMocks(page, { assets: GRID_ASSETS });
  await page.goto('/photos');

  const compare = page.getByRole('button', { name: 'Compare selected' });
  const survey = page.getByRole('button', { name: 'Survey selected' });
  const select = (name: string) =>
    page.locator(`[data-name="${name}"]`).getByRole('button', { name: 'Select', exact: true });

  await select('IMG_0001.ARW').click();
  await expect(compare).toHaveCount(0);
  await expect(survey).toHaveCount(0);

  await select('IMG_0002.ARW').click();
  await expect(compare).toBeEnabled();
  await expect(survey).toHaveCount(0);

  await select('IMG_0003.ARW').click();
  await expect(survey).toBeEnabled();
  await expect(compare).toHaveCount(0);

  await page.keyboard.press('ControlOrMeta+a');
  await expect(page.getByText('10 selected')).toBeVisible();
  await expect(compare).toHaveCount(0);
  await survey.hover();
  await expect(page.getByText(/^Survey the first 9/)).toBeVisible();
  await survey.click();
  await expect(page.getByRole('img', { name: /^IMG_\d+\.ARW$/ })).toHaveCount(9);
});

test('the library sidebar exposes the current page and section state', async ({ page }) => {
  await installMocks(page);

  await page.goto('/photos');

  await expect(page.getByRole('link', { name: /^Photos/ })).toHaveAttribute('aria-current', 'page');
  await expect(page.getByRole('link', { name: /^Favorites/ })).not.toHaveAttribute(
    'aria-current',
    'page'
  );

  const albums = page.getByRole('button', { name: /^(Show|Hide) albums$/ });
  await expect(albums).toHaveAttribute('aria-expanded', 'false');
  await albums.click();
  await expect(albums).toHaveAttribute('aria-expanded', 'true');
});

test('a sidebar section label opens its index page while the chevron alone folds it', async ({
  page
}) => {
  await installMocks(page);
  await page.goto('/photos');
  const sidebar = page.getByRole('complementary', { name: 'Library' });

  const toggle = sidebar.getByRole('button', { name: 'Show albums' });
  await toggle.hover();
  await expect(page.locator('[data-tooltip-content]', { hasText: 'Show albums' })).toBeVisible();
  await expect(sidebar.getByRole('link', { name: /^See all/ })).toHaveCount(0);

  const albums = sidebar.getByRole('link', { name: /^Albums/ });
  await albums.click();
  await expect(page).toHaveURL('/albums');
  await expect(albums).toHaveAttribute('aria-current', 'page');
  await expect(toggle).toHaveAttribute('aria-expanded', 'false');

  for (const [label, url] of [
    ['People', '/people'],
    ['Tags', '/tags'],
    ['Folders', '/folders']
  ] as const) {
    await sidebar.getByRole('link', { name: new RegExp(`^${label}`) }).click();
    await expect(page).toHaveURL(url);
  }
});

test('collection rows expose current state only on their own route', async ({ page }) => {
  await installMocks(page);
  await page.route('**/api/tags', (route) =>
    route.fulfill(json([{ id: 'shared-id', name: 'Travel', value: 'Travel', assetCount: 3 }]))
  );
  await page.route('**/api/albums', (route) =>
    route.fulfill(
      json([
        {
          id: 'shared-id',
          albumName: 'Trips',
          assetCount: 3,
          albumThumbnailAssetId: null
        }
      ])
    )
  );

  await page.goto('/tags/shared-id');
  const sidebar = page.getByRole('complementary', { name: 'Library' });
  const tags = sidebar.getByRole('link', { name: /^Tags/ });
  await expect(sidebar.getByRole('button', { name: 'Show tags' })).toHaveAttribute(
    'aria-expanded',
    'false'
  );
  await expect(tags).toHaveAttribute('aria-current', 'location');

  await sidebar.getByRole('button', { name: 'Show tags' }).click();
  await expect(page.getByRole('link', { name: 'Travel' })).toHaveAttribute('aria-current', 'page');
  await expect(tags).toHaveAttribute('aria-current', 'location');

  await page.getByRole('button', { name: 'Show albums' }).click();
  await expect(page.getByRole('link', { name: /Trips/ })).not.toHaveAttribute(
    'aria-current',
    'page'
  );
});

test('an empty browse route keeps its header and names the empty state', async ({ page }) => {
  await installMocks(page, { assets: [] });

  await page.goto('/photos');

  await expect(page.getByRole('heading', { name: 'Photos', exact: true })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'No photos' })).toBeVisible();
  await expect(page.getByRole('link', { name: ASSET_SUMMARY.originalFileName })).toHaveCount(0);
});
