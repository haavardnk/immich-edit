import { expect, test, type Page } from '@playwright/test';
import {
  bulkCullBar,
  loupePhoto,
  openBulkEdits,
  openBulkExport,
  openBulkPicker,
  selectedNames
} from './browse';
import { watchGhosts } from './ghosts';
import { installMocks, json, mockAlbumSummary, numberedAssets } from './helpers';

const ASSETS = numberedAssets(2);

interface AssetUpdate {
  id: string;
  isFavorite?: boolean;
  rating?: number | null;
}

async function installBulkMocks(page: Page, assets = ASSETS): Promise<AssetUpdate[]> {
  const updates: AssetUpdate[] = [];
  const favorites = new Map(assets.map((a) => [a.id, a.isFavorite]));
  const ratings = new Map<string, number | null | undefined>(
    assets.map((a) => [a.id, a.exifInfo?.rating])
  );
  await installMocks(page, { assets });
  await page.route('**/api/assets/*', async (route) => {
    const request = route.request();
    const id = new URL(request.url()).pathname.split('/').pop() ?? '';
    if (request.method() !== 'PUT') return route.fallback();
    const body = (request.postDataJSON() as Omit<AssetUpdate, 'id'>) ?? {};
    if (body.rating === 0) return route.fulfill({ status: 400, body: '{}' });
    updates.push({ id, ...body });
    if (body.isFavorite !== undefined) favorites.set(id, body.isFavorite);
    if (body.rating !== undefined) ratings.set(id, body.rating);
    const asset = assets.find((a) => a.id === id) ?? assets[0];
    return route.fulfill(
      json({
        ...asset,
        isFavorite: favorites.get(id) ?? false,
        exifInfo: { ...asset?.exifInfo, rating: ratings.get(id) ?? null },
        tags: []
      })
    );
  });
  await page.addInitScript(() => {
    localStorage.setItem('immich-edit:settings', JSON.stringify({ metadataPushConsented: true }));
  });
  return updates;
}

async function selectBoth(page: Page): Promise<void> {
  const select = page.getByRole('button', { name: 'Select', exact: true });
  await select.nth(0).click();
  await select.nth(0).click();
  await expect(page.getByText('2 selected')).toBeVisible();
}

test('the bulk bar favorites every selected asset', async ({ page }) => {
  const updates = await installBulkMocks(page);

  await page.goto('/photos');
  await selectBoth(page);
  const heart = bulkCullBar(page).getByRole('button', { name: /^Favorite \(/ });
  await expect(heart).toHaveAttribute('aria-pressed', 'false');
  await heart.click();

  await expect(page.getByText('Updated 2 assets')).toBeVisible();
  expect(updates.map((update) => update.id).sort()).toEqual(ASSETS.map((a) => a.id).sort());
  expect(updates.every((update) => update.isFavorite === true)).toBe(true);
  await expect(page.getByRole('img', { name: 'Favorite' })).toHaveCount(2);
  await expect(bulkCullBar(page).getByRole('button', { name: /^Unfavorite \(/ })).toHaveAttribute(
    'aria-pressed',
    'true'
  );
});

test('a mixed selection shows mixed state and sets every asset the same way', async ({ page }) => {
  const assets = numberedAssets(2).map((asset, index) =>
    index === 0
      ? { ...asset, isFavorite: true, exifInfo: { rating: 2 } }
      : { ...asset, exifInfo: { rating: 0 } }
  );
  const updates = await installBulkMocks(page, assets);

  await page.goto('/photos');
  await selectBoth(page);
  const bar = bulkCullBar(page);
  const heart = bar.getByRole('button', { name: /^Favorite \(/ });
  await expect(heart).toHaveAttribute('aria-pressed', 'mixed');
  await expect(bar.getByRole('radiogroup', { name: 'Rating, mixed' })).toBeVisible();

  await heart.click();
  await expect(page.getByText('Updated 2 assets')).toBeVisible();
  expect(updates.map((update) => update.isFavorite)).toEqual([true, true]);
  await expect(bar.getByRole('button', { name: /^Unfavorite \(/ })).toHaveAttribute(
    'aria-pressed',
    'true'
  );
});

test('the bulk bar rates and then clears the rating of a selection', async ({ page }) => {
  const updates = await installBulkMocks(page);

  await page.goto('/photos');
  await selectBoth(page);
  const bar = bulkCullBar(page);
  await bar.getByRole('radio', { name: '3 stars', exact: true }).click();
  await expect(page.getByText('Updated 2 assets')).toBeVisible();
  await expect(bar.getByRole('radio', { name: '3 stars', exact: true })).toBeChecked();

  await bar.getByRole('radio', { name: '3 stars', exact: true }).click();
  await expect.poll(() => updates.length).toBe(4);
  expect(updates.slice(0, 2).every((update) => update.rating === 3)).toBe(true);
  expect(updates.slice(2).every((update) => update.rating === null)).toBe(true);
  await expect(bar.getByRole('radio', { name: '3 stars', exact: true })).not.toBeChecked();
});

const ALBUM = mockAlbumSummary({
  id: 'album-1',
  albumName: 'Review album',
  assetIds: ['a', 'b'],
  updatedAt: '2024-01-01T00:00:00Z'
});

async function installAlbumMocks(page: Page): Promise<Array<{ method: string; ids: string[] }>> {
  const calls: Array<{ method: string; ids: string[] }> = [];
  await installBulkMocks(page);
  await page.route(/\/api\/albums(\?.*)?$/, (route) => route.fulfill(json([ALBUM])));
  await page.route('**/api/albums/membership', (route) => {
    const { ids } = route.request().postDataJSON() as { ids: string[] };
    return route.fulfill(json(Object.fromEntries(ids.map((id) => [id, [ALBUM]]))));
  });
  await page.route('**/api/albums/album-1', (route) => route.fulfill(json(ALBUM)));
  await page.route('**/api/albums/album-1/assets', (route) => {
    const request = route.request();
    const ids = (request.postDataJSON() as { ids: string[] }).ids;
    calls.push({ method: request.method(), ids });
    return route.fulfill(json(ids.map((id) => ({ id, success: true }))));
  });
  return calls;
}

test('removing a selection from the open album drops its tiles', async ({ page }) => {
  const calls = await installAlbumMocks(page);
  await page.goto('/albums/album-1');
  await selectBoth(page);

  await openBulkPicker(page, 'Albums…');
  const review = page.getByRole('checkbox', { name: /^Review album/ });
  await expect(review).toHaveAttribute('aria-checked', 'true');
  await review.click();
  await page.getByRole('button', { name: 'Apply', exact: true }).click();

  await expect(page.getByText('Updated albums for 2 photos')).toBeVisible();
  expect(calls).toEqual([{ method: 'DELETE', ids: ASSETS.map((a) => a.id) }]);
  for (const asset of ASSETS) {
    await expect(page.locator(`[data-name="${asset.originalFileName}"]`)).toHaveCount(0);
  }
});

for (const [selection, owners, stackable] of [
  ['only other users’ photos', ['partner', 'partner'], false],
  ['some of your own photos', [undefined, 'partner'], true]
] as const) {
  test(`bulk export to Immich with ${selection} ${stackable ? 'can' : 'cannot'} stack`, async ({
    page
  }) => {
    await installMocks(page, {
      assets: ASSETS.map((asset, index) => ({ ...asset, ownerId: owners[index] }))
    });
    await page.goto('/photos');
    await selectBoth(page);
    const dialog = await openBulkExport(page);
    await dialog.getByRole('radio', { name: 'To Immich' }).click();

    await expect(dialog.getByRole('checkbox', { name: 'Stack with original' })).toBeEnabled({
      enabled: stackable
    });
  });
}

test('the preset picker opens above the edits menu', async ({ page }) => {
  await installMocks(page, {
    assets: ASSETS,
    presets: [{ id: 'preset-warm', name: 'Warm', group_name: null, manifest: { ops: {} } }]
  });

  await page.goto('/photos');
  await selectBoth(page);
  const menu = await openBulkEdits(page);
  await expect(menu.getByRole('button', { name: 'Paste only…', exact: true })).toHaveCount(0);
  await menu.getByRole('button', { name: 'Apply preset…', exact: true }).click();
  const flyout = page
    .locator('[data-popover-content]')
    .filter({ has: page.getByRole('textbox', { name: 'Search presets' }) });
  await expect(flyout.getByRole('button', { name: 'Apply', exact: true })).toBeDisabled();
  await flyout.getByRole('button', { name: 'Warm', exact: true }).click();
  await expect(flyout.getByRole('button', { name: 'Warm', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true'
  );

  await expect(flyout.getByRole('button', { name: 'Apply Warm to 2' })).toBeEnabled();
  await expect(menu).toBeVisible();
});

test('grid shortcuts copy edits from one photo and paste them onto a selection', async ({
  page
}) => {
  const [source, second, third] = numberedAssets(3);
  if (!source || !second || !third) throw new Error('missing assets');
  await installMocks(page, {
    assets: [source, second, third],
    edits: [{ id: source.id, hash: 'h1', updated_at: '2024-05-01T00:00:00Z' }]
  });
  await page.goto('/photos');
  const tile = (name: string) => page.locator(`[data-name="${name}"]`);
  await expect(tile(source.originalFileName)).toBeVisible();
  await expect(
    tile(source.originalFileName).getByRole('img', { name: 'Edited', exact: true })
  ).toBeVisible();

  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ControlOrMeta+c');
  const dialog = page.getByRole('dialog', { name: 'Copy settings' });
  await dialog.getByRole('button', { name: 'Copy', exact: true }).click();
  await expect(dialog).toBeHidden();
  await page.keyboard.press('Escape');
  await expect(page.getByText('1 selected')).toBeHidden();

  await tile(second.originalFileName).getByRole('button', { name: 'Select' }).click();
  await tile(third.originalFileName).getByRole('button', { name: 'Select' }).click();
  await expect(page.getByText('2 selected')).toBeVisible();

  const job = page.waitForRequest((r) => r.method() === 'POST' && r.url().endsWith('/api/jobs'));
  await page.keyboard.press('ControlOrMeta+v');
  const body = (await job).postDataJSON() as { kind: string; asset_ids: string[] };
  expect(body.kind).toBe('paste_edits');
  expect(body.asset_ids.sort()).toEqual([second.id, third.id].sort());
});

test('one selected photo gets its name, View and Edit instead of compare', async ({ page }) => {
  await installBulkMocks(page);
  await page.goto('/photos');
  const [first] = ASSETS;
  if (!first) throw new Error('missing asset');
  await page
    .locator(`[data-name="${first.originalFileName}"]`)
    .getByRole('button', { name: 'Select' })
    .click();

  const bar = page.getByRole('toolbar', { name: 'Selection actions' });
  await expect(bar.getByText(first.originalFileName)).toBeVisible();
  await expect(bar.getByRole('button', { name: /^(Compare|Survey) selected$/ })).toHaveCount(0);
  await expect(bar.getByRole('button', { name: 'Select all' })).toBeVisible();
  const view = bar.getByRole('button', { name: 'View selected' });
  await view.scrollIntoViewIfNeeded();
  await view.hover();
  await expect(page.locator('[data-tooltip-content]', { hasText: 'View selected' })).toBeVisible();
  await view.click();
  await expect(loupePhoto(page, first.originalFileName)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-loupe-root]')).toHaveCount(0);
  expect(await selectedNames(page)).toEqual([first.originalFileName]);

  const ghosts = await watchGhosts(page);
  const edit = bar.getByRole('link', { name: 'Edit selected' });
  await expect(edit).not.toHaveAttribute('type');
  await edit.click();
  await expect(page).toHaveURL(new RegExp(`/assets/${first.id}`));
  await expect.poll(ghosts.count).toBe(1);
});
