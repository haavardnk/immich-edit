import { expect, test, type Page } from '@playwright/test';
import { bulkBar, bulkCullBar, openBulkPicker, pick, selectedNames, tile } from './browse';
import {
  asVideo,
  installMocks,
  json,
  numberedAssets,
  openFilters,
  type InstallOpts,
  type MockAssetSummary
} from './helpers';
import { tapCentre } from './touch';
import { appBar, open } from './touchShell';

const [PHOTO, CLIP] = numberedAssets(2) as [MockAssetSummary, MockAssetSummary];
const VIDEO = asVideo(CLIP);
const ASSETS = [PHOTO, VIDEO];
const LANDSCAPE = { id: 'tag-1', name: 'Landscape', value: 'Landscape' };

type TagChange = { tagId: string; assetId: string; added: boolean };
type Update = { id: string; isFavorite?: boolean; rating?: number | null };

async function openGrid(page: Page, opts: InstallOpts = {}) {
  const tags: TagChange[] = [];
  const updates: Update[] = [];
  await installMocks(page, {
    assets: ASSETS,
    metadataPushConsented: true,
    tags: [LANDSCAPE],
    onTagAsset: (change) => void tags.push(change),
    ...opts
  });
  await page.route('**/api/assets/*', (route) => {
    const request = route.request();
    if (request.method() !== 'PUT') return route.fallback();
    const id = new URL(request.url()).pathname.split('/').pop() ?? '';
    const body = (request.postDataJSON() as Omit<Update, 'id'>) ?? {};
    updates.push({ id, ...body });
    const asset = ASSETS.find((a) => a.id === id) ?? VIDEO;
    return route.fulfill(
      json({
        ...asset,
        isFavorite: body.isFavorite ?? asset.isFavorite,
        exifInfo: { rating: body.rating ?? null },
        tags: []
      })
    );
  });
  await page.goto('/photos');
  await expect(tile(page, VIDEO.originalFileName)).toBeVisible();
  return { tags, updates };
}

test('a video tile shows its length and never offers the editor', async ({ page }) => {
  await openGrid(page);
  const video = tile(page, VIDEO.originalFileName);

  await expect(video.getByRole('img', { name: 'Video, 0:42' })).toBeVisible();
  await video.hover();
  await expect(video.getByRole('link', { name: 'Edit' })).toHaveCount(0);
  await expect(video.locator('a[href^="/assets/"]')).toHaveCount(0);
  await tile(page, PHOTO.originalFileName).hover();
  await expect(
    tile(page, PHOTO.originalFileName).getByRole('link', { name: 'Edit' })
  ).toBeVisible();
  await expect(page.getByText('2 items', { exact: true })).toBeVisible();
});

test('a focused video takes culling keys but refuses the editor key', async ({ page }) => {
  const { updates } = await openGrid(page);
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await expect(tile(page, VIDEO.originalFileName)).toHaveAttribute('data-selected', 'true');

  await page.keyboard.press('d');
  await expect(
    page.getByRole('status').filter({ hasText: 'Videos cannot be edited.' })
  ).toBeVisible();
  await expect(page).toHaveURL(/\/photos/);

  await page.keyboard.press('3');
  await expect.poll(() => updates.at(-1)).toEqual({ id: VIDEO.id, rating: 3 });
  await page.keyboard.press('p');
  await expect.poll(() => updates.at(-1)).toEqual({ id: VIDEO.id, isFavorite: true });
});

test('videos take stars, favorite, reject and labels from the culling pill', async ({ page }) => {
  const { tags, updates } = await openGrid(page);
  await pick(page, VIDEO.originalFileName);
  const pill = bulkCullBar(page);

  await pill.getByRole('radio', { name: '4 stars', exact: true }).click();
  await expect.poll(() => updates.at(-1)).toEqual({ id: VIDEO.id, rating: 4 });
  await pill.getByRole('button', { name: /^Favorite \(/ }).click();
  await expect.poll(() => updates.at(-1)).toEqual({ id: VIDEO.id, isFavorite: true });

  await pill.getByRole('button', { name: 'Yellow label' }).click();
  await expect(page.getByText('Yellow label on 1 video')).toBeVisible();
  await expect(
    tile(page, VIDEO.originalFileName).getByRole('img', { name: 'Yellow label' })
  ).toBeVisible();

  const before = tags.length;
  await pill.getByRole('button', { name: /^Reject/ }).click();
  await expect.poll(() => tags.length).toBeGreaterThan(before);
  expect(tags.slice(before).every((change) => change.assetId === VIDEO.id)).toBe(true);
});

test('videos join albums and tags from the organise menu', async ({ page }) => {
  const calls: { album: string; ids: string[] }[] = [];
  const { tags } = await openGrid(page, {
    albums: [{ id: 'album-1', albumName: 'Trips', assetIds: [] }]
  });
  await page.route('**/api/albums/*/assets', (route) => {
    const request = route.request();
    const ids = (request.postDataJSON() as { ids: string[] }).ids;
    calls.push({ album: request.url().split('/').at(-2) ?? '', ids });
    return route.fulfill(json(ids.map((id) => ({ id, success: true }))));
  });
  await pick(page, VIDEO.originalFileName);

  const albums = await openBulkPicker(page, 'Albums…');
  await albums.getByRole('checkbox', { name: /^Trips/ }).click();
  await expect(albums).toContainText('Add 1 video');
  await page.getByRole('button', { name: 'Apply', exact: true }).click();
  await expect(page.getByText('Updated albums for 1 video')).toBeVisible();
  expect(calls).toEqual([{ album: 'album-1', ids: [VIDEO.id] }]);
  await expect(page.locator('[data-bulk-pick]')).toHaveCount(0);

  const picker = await openBulkPicker(page, 'Tags…');
  await picker.getByRole('checkbox', { name: /^Landscape/ }).click();
  await page.getByRole('button', { name: 'Apply', exact: true }).click();
  await expect.poll(() => tags).toEqual([{ tagId: LANDSCAPE.id, assetId: VIDEO.id, added: true }]);
});

test('a mixed selection locks Edits and Export and deselects the videos', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await openGrid(page);
  await pick(page, PHOTO.originalFileName);
  await pick(page, VIDEO.originalFileName);

  const bar = bulkBar(page);
  const edits = bar.getByRole('button', { name: 'Edits', exact: true });
  const exporting = bar.getByRole('button', { name: 'Export selected photos' });
  await expect(edits).toBeDisabled();
  await expect(exporting).toBeDisabled();
  await edits.hover({ force: true });
  await expect(
    page.getByText('Some selected items are videos. Only photos can be edited.')
  ).toBeVisible();
  await expect(
    bulkCullBar(page).getByRole('radio', { name: '3 stars', exact: true })
  ).toBeEnabled();

  await bulkCullBar(page).getByRole('button', { name: 'Deselect videos' }).click();
  expect(await selectedNames(page)).toEqual([PHOTO.originalFileName]);
  await expect(edits).toBeEnabled();
  await expect(exporting).toBeEnabled();
  await expect(bulkCullBar(page).getByRole('button', { name: 'Deselect videos' })).toHaveCount(0);
});

test('the media filter narrows the grid to videos', async ({ page }) => {
  const filters: unknown[] = [];
  await openGrid(page, { onMetadata: (body) => void filters.push(body.filter) });
  const panel = await openFilters(page, 'Library');

  await panel
    .getByRole('radiogroup', { name: 'Media', exact: true })
    .getByRole('radio', { name: 'Videos', exact: true })
    .click();

  await expect(tile(page, PHOTO.originalFileName)).toHaveCount(0);
  await expect(tile(page, VIDEO.originalFileName)).toBeVisible();
  await expect(page.getByText('1 video', { exact: true })).toBeVisible();
  await expect(page.getByRole('list', { name: 'Active filters' })).toContainText('Videos');
  await expect(page).toHaveURL(/media=videos/);
  expect(filters.at(-1)).toMatchObject({ media: 'videos' });
});

test.describe('videos on a phone', { tag: ['@touch', '@phone'] }, () => {
  async function selectBoth(page: Page): Promise<void> {
    await open(page, '/photos', { assets: ASSETS, metadataPushConsented: true });
    await page.getByRole('button', { name: 'Select photos' }).tap();
    await tapCentre(page, tile(page, PHOTO.originalFileName));
    await tapCentre(page, tile(page, VIDEO.originalFileName));
    await expect(appBar(page)).toContainText('2 selected');
  }

  test('the badge shows and Edits explains and deselects the videos', async ({ page }) => {
    await selectBoth(page);
    await expect(
      tile(page, VIDEO.originalFileName).getByRole('img', { name: 'Video, 0:42' })
    ).toBeVisible();
    await expect(bulkCullBar(page)).not.toHaveAttribute('aria-disabled');

    const edits = bulkBar(page).getByRole('button', { name: 'Edits', exact: true });
    await expect(edits).toHaveAttribute('aria-disabled', 'true');
    await edits.tap({ force: true });
    const toast = page.getByRole('status').filter({ hasText: 'Some selected items are videos' });
    await expect(toast).toBeVisible();
    await expect(page.getByRole('dialog', { name: 'Edits' })).toHaveCount(0);

    await toast.getByRole('button', { name: 'Deselect videos' }).tap();
    await expect(appBar(page)).toContainText('1 selected');
    expect(await selectedNames(page)).toEqual([PHOTO.originalFileName]);
    await expect(edits).not.toHaveAttribute('aria-disabled');
  });

  test('a lone video takes culling marks and Edits explains why it cannot', async ({ page }) => {
    const { updates } = await openGrid(page);
    await page.getByRole('button', { name: 'Select photos' }).tap();
    await tapCentre(page, tile(page, VIDEO.originalFileName));
    await expect(appBar(page)).toContainText('1 selected');

    await bulkCullBar(page).getByRole('radio', { name: '4 stars', exact: true }).tap();
    await expect.poll(() => updates.at(-1)).toEqual({ id: VIDEO.id, rating: 4 });

    const edit = bulkBar(page).getByRole('button', { name: 'Edits', exact: true });
    await expect(edit).toHaveAttribute('aria-disabled', 'true');
    await edit.tap({ force: true });
    await expect(
      page.getByRole('status').filter({ hasText: 'Videos cannot be edited.' })
    ).toBeVisible();
    await expect(page).toHaveURL(/\/photos/);
  });

  test('Export refuses a video selection with its reason', async ({ page }) => {
    await selectBoth(page);
    await tapCentre(page, tile(page, PHOTO.originalFileName));
    await expect(appBar(page)).toContainText('1 selected');

    const exporting = bulkBar(page).getByRole('button', { name: 'Export selected photos' });
    await expect(exporting).toHaveAttribute('aria-disabled', 'true');
    await exporting.tap({ force: true });
    await expect(
      page.getByRole('status').filter({ hasText: 'Videos cannot be exported.' })
    ).toBeVisible();
    await expect(page.getByRole('dialog', { name: /^Export/ })).toHaveCount(0);
  });
});
