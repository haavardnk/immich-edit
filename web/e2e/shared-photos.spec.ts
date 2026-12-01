import { expect, test, type Page } from '@playwright/test';
import { bulkBar, bulkCullBar, pick, selectedNames, tile } from './browse';
import { asVideo, installMocks, json, numberedAssets, type MockAssetSummary } from './helpers';
import { appBar, mockLibrary, selectTwo } from './touchShell';

const OLA = '7b1c2d3e-4f50-4a61-8b72-9c83d4e5f601';
const [OWN, SHARED, THIRD] = numberedAssets(3) as [
  MockAssetSummary,
  MockAssetSummary,
  MockAssetSummary
];
const ASSETS = [OWN, { ...SHARED, ownerId: OLA }, THIRD];

async function mockOla(page: Page, found = true): Promise<{ lookups: string[] }> {
  const seen = { lookups: [] as string[] };
  await page.route('**/api/users/*', (route) => {
    seen.lookups.push(new URL(route.request().url()).pathname);
    return route.fulfill(
      found
        ? json({ id: OLA, name: 'Ola', avatarColor: 'green' })
        : json({ code: 'upstream_rejected', message: 'User not found' }, 422)
    );
  });
  return seen;
}

test('a selected photo shared by another user shows its owner', async ({ page }) => {
  await installMocks(page, { assets: ASSETS });
  const seen = await mockOla(page);
  await page.goto('/photos');

  await pick(page, OWN.originalFileName);
  await pick(page, SHARED.originalFileName);

  const owner = tile(page, SHARED.originalFileName).getByRole('img', { name: 'Shared by Ola' });
  await expect(owner).toBeVisible();
  await expect(owner).toHaveText('O');
  await expect(
    tile(page, OWN.originalFileName).getByRole('img', { name: /^Shared by/ })
  ).toHaveCount(0);

  await tile(page, SHARED.originalFileName).getByRole('button', { name: 'Deselect' }).click();
  await expect(owner).toHaveCount(0);
  await pick(page, SHARED.originalFileName);
  await expect(owner).toBeVisible();
  expect(seen.lookups).toEqual([`/api/users/${OLA}`]);
  await expect(bulkBar(page)).toBeVisible();
});

test('an owner that cannot be looked up shows a person glyph and no error', async ({ page }) => {
  await installMocks(page, { assets: ASSETS });
  const seen = await mockOla(page, false);
  await page.goto('/photos');

  const lookup = page.waitForResponse('**/api/users/*');
  await pick(page, SHARED.originalFileName);
  await lookup;

  const glyph = tile(page, SHARED.originalFileName).getByRole('img', {
    name: 'Shared by another Immich user'
  });
  await expect(glyph).toBeVisible();
  await tile(page, SHARED.originalFileName).getByRole('button', { name: 'Deselect' }).click();
  await pick(page, SHARED.originalFileName);
  await expect(glyph).toBeVisible();
  expect(seen.lookups).toHaveLength(1);
  await expect(page.getByRole('status').filter({ hasText: 'User not found' })).toHaveCount(0);
});

test('@touch the owner toast deselects the shared photos', async ({ page }) => {
  await mockLibrary(page, { assets: ASSETS, metadataPushConsented: true });
  await mockOla(page);
  await page.goto('/photos');
  await expect(page.locator('html')).toHaveAttribute('data-layout', 'touch');
  await selectTwo(page);

  await expect(bulkCullBar(page)).toHaveAttribute('aria-disabled', 'true');
  const metadata = bulkBar(page).getByRole('button', { name: 'Metadata', exact: true });
  await expect(metadata).toHaveAttribute('aria-disabled', 'true');
  await metadata.tap({ force: true });
  const toast = page.getByRole('status').filter({ hasText: 'Some selected photos are shared' });
  await expect(toast).toBeVisible();
  await expect(page.getByRole('dialog', { name: 'Metadata' })).toHaveCount(0);

  await bulkCullBar(page)
    .getByRole('button', { name: /^Favorite/ })
    .tap({ force: true });
  await expect(toast).toHaveCount(1);
  await toast.getByRole('button', { name: 'Deselect shared' }).tap();

  await expect(appBar(page)).toContainText('1 selected');
  expect(await selectedNames(page)).toEqual([OWN.originalFileName]);
  await expect(bulkCullBar(page)).not.toHaveAttribute('aria-disabled');
});

test('the culling pill explains a shared selection and deselects it', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await installMocks(page, { assets: ASSETS, metadataPushConsented: true });
  await mockOla(page);
  await page.goto('/photos');
  for (const asset of ASSETS) await pick(page, asset.originalFileName);

  const pill = bulkCullBar(page);
  const favorite = pill.getByRole('button', { name: /^Favorite/ });
  await expect(favorite).toBeDisabled();
  await favorite.hover({ force: true });
  await expect(page.getByText(/^Some selected photos are shared/)).toBeVisible();

  await pill.getByRole('button', { name: 'Deselect shared' }).click();
  await expect(bulkBar(page)).toContainText('2 selected');
  expect(await selectedNames(page)).toEqual([OWN.originalFileName, THIRD.originalFileName]);
  await expect(favorite).toBeEnabled();
  await expect(pill.getByRole('button', { name: 'Deselect shared' })).toHaveCount(0);
});

test('a shared video is blocked for both causes and either deselect clears it', async ({
  page
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const clip = { ...asVideo(SHARED), ownerId: OLA };
  await installMocks(page, { assets: [OWN, clip, THIRD], metadataPushConsented: true });
  await mockOla(page);
  await page.goto('/photos');
  await pick(page, OWN.originalFileName);
  await pick(page, clip.originalFileName);

  const pill = bulkCullBar(page);
  const edits = bulkBar(page).getByRole('button', { name: 'Edits', exact: true });
  await expect(pill.getByRole('button', { name: /^Favorite/ })).toBeDisabled();
  await expect(edits).toBeDisabled();
  await expect(pill.getByRole('button', { name: 'Deselect shared' })).toBeVisible();
  await expect(pill.getByRole('button', { name: 'Deselect videos' })).toBeVisible();

  await pill.getByRole('button', { name: 'Deselect videos' }).click();
  expect(await selectedNames(page)).toEqual([OWN.originalFileName]);
  await expect(pill.getByRole('button', { name: /^Favorite/ })).toBeEnabled();
  await expect(edits).toBeEnabled();
  await expect(pill.getByRole('button', { name: /^Deselect (shared|videos)$/ })).toHaveCount(0);

  await pick(page, clip.originalFileName);
  await pill.getByRole('button', { name: 'Deselect shared' }).click();
  expect(await selectedNames(page)).toEqual([OWN.originalFileName]);
  await expect(pill.getByRole('button', { name: /^Deselect (shared|videos)$/ })).toHaveCount(0);
});
