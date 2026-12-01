import { expect, test, type Locator, type Page } from '@playwright/test';
import { restingBox, type Box } from './animations';
import { bulkBar, loupePhoto, loupeToolbar, pick, tile } from './browse';
import { expectStartsAt, watchGhosts, type Ghosts } from './ghosts';
import { installMocks, makePng, numberedAssets, openLoupeFromGrid } from './helpers';
import { appBar, open, tapTile } from './touchShell';

const ASSETS = numberedAssets(3);
const NAMES = ASSETS.map((asset) => asset.originalFileName);
const MOCKS = { assets: ASSETS, previewBody: makePng(360, 240, 120) };

function tileImage(page: Page, index: number): Locator {
  return page.locator(`[data-asset-id="${ASSETS[index]!.id}"] img`).first();
}

function tileRects(page: Page, count: number): Promise<Box[]> {
  return Promise.all(
    Array.from({ length: count }, (_, index) => restingBox(tileImage(page, index)))
  );
}

async function paneRects(page: Page, count: number): Promise<Box[]> {
  const images = NAMES.slice(0, count).map((name) => loupePhoto(page, name));
  for (const image of images)
    await expect
      .poll(() => image.evaluate((el: HTMLImageElement) => el.complete && el.naturalWidth > 0))
      .toBe(true);
  return Promise.all(images.map(restingBox));
}

async function expectEntry(page: Page, ghosts: Ghosts, tiles: Box[]): Promise<Box[]> {
  for (const name of NAMES.slice(0, tiles.length))
    await expect(loupePhoto(page, name)).toBeVisible();
  await expect.poll(ghosts.count).toBe(tiles.length);
  expectStartsAt(await ghosts.starts(), tiles);
  await expect(page.locator('body > canvas')).toHaveCount(0);
  return paneRects(page, tiles.length);
}

async function expectExit(page: Page, ghosts: Ghosts, panes: Box[]): Promise<void> {
  await expect(page.locator('[data-loupe-root]')).toHaveCount(0);
  await expect.poll(ghosts.count).toBe(panes.length * 2);
  expectStartsAt((await ghosts.starts()).slice(panes.length), panes);
  await expect(page.locator('body > canvas')).toHaveCount(0);
  for (const index of panes.keys()) await expect(tileImage(page, index)).toBeVisible();
}

async function expectSingle(page: Page, ghosts: Ghosts, panes: Box[]): Promise<void> {
  const before = panes.length;
  await expect(page.getByTestId('loupe-track')).toBeVisible();
  await expect(page.locator('[data-pane-id]')).toHaveCount(0);
  await expect.poll(ghosts.count).toBe(before + panes.length);
  expectStartsAt((await ghosts.starts()).slice(before), panes);
  await expect(page.locator('body > canvas')).toHaveCount(0);
  await expect(loupePhoto(page, NAMES[0]!)).toBeVisible();
}

async function openGrid(page: Page): Promise<Ghosts> {
  await installMocks(page, MOCKS);
  await page.goto('/photos');
  await expect(tile(page, NAMES[2]!)).toBeVisible();
  return watchGhosts(page);
}

test('bulk Compare flies the picks into their panes and Back flies them home', async ({ page }) => {
  const ghosts = await openGrid(page);
  for (const name of NAMES.slice(0, 2)) await pick(page, name);
  const open = bulkBar(page).getByRole('button', { name: 'Compare selected' });
  await open.hover();
  const tiles = await tileRects(page, 2);

  await open.click();
  const panes = await expectEntry(page, ghosts, tiles);

  await page.getByRole('button', { name: /^Back/ }).click();
  await expectExit(page, ghosts, panes);
});

test('bulk Survey flies every pick into a pane and G flies them home', async ({ page }) => {
  const ghosts = await openGrid(page);
  for (const name of NAMES) await pick(page, name);
  const open = bulkBar(page).getByRole('button', { name: 'Survey selected' });
  await open.hover();
  const tiles = await tileRects(page, 3);

  await open.click();
  const panes = await expectEntry(page, ghosts, tiles);

  await page.keyboard.press('g');
  await expectExit(page, ghosts, panes);
});

test('Escape from Compare flies the focused pick into the single loupe', async ({ page }) => {
  const ghosts = await openGrid(page);
  for (const name of NAMES.slice(0, 2)) await pick(page, name);
  const open = bulkBar(page).getByRole('button', { name: 'Compare selected' });
  await open.hover();
  const tiles = await tileRects(page, 2);
  await open.click();
  const panes = await expectEntry(page, ghosts, tiles);

  await page.keyboard.press('Escape');
  await expectSingle(page, ghosts, panes);
});

test('E from Survey flies the focused pick into the single loupe', async ({ page }) => {
  const ghosts = await openGrid(page);
  for (const name of NAMES) await pick(page, name);
  const open = bulkBar(page).getByRole('button', { name: 'Survey selected' });
  await open.hover();
  const tiles = await tileRects(page, 3);
  await open.click();
  const panes = await expectEntry(page, ghosts, tiles);

  await page.keyboard.press('e');
  await expectSingle(page, ghosts, panes);
});

test('C from the single loupe flies the photo into its pane', async ({ page }) => {
  const ghosts = await openGrid(page);
  await openLoupeFromGrid(page);
  await expect(page.getByTestId('loupe-track')).toBeVisible();
  await expect.poll(ghosts.count).toBe(1);
  await expect(page.locator('body > canvas')).toHaveCount(0);
  const [photo] = await paneRects(page, 1);

  await page.keyboard.press('c');
  await expect(page.locator('[data-pane-id]')).toHaveCount(2);
  await expect.poll(ghosts.count).toBe(2);
  expectStartsAt((await ghosts.starts()).slice(1), [photo!]);
  await expect(page.locator('body > canvas')).toHaveCount(0);
});

async function openTouchGrid(page: Page, count: number): Promise<{ ghosts: Ghosts; tiles: Box[] }> {
  await open(page, '/photos', MOCKS);
  await expect(tile(page, NAMES[2]!)).toBeVisible();
  const ghosts = await watchGhosts(page);
  await page.getByRole('button', { name: 'Select photos' }).tap();
  for (const name of NAMES.slice(0, count)) await tapTile(page, name);
  await expect(appBar(page)).toContainText(`${count} selected`);
  return { ghosts, tiles: await tileRects(page, count) };
}

async function closeTouch(page: Page): Promise<void> {
  await loupeToolbar(page).getByRole('button', { name: /^Back/ }).tap();
}

async function singleTouch(page: Page, ghosts: Ghosts, panes: Box[]): Promise<void> {
  await loupeToolbar(page)
    .getByRole('radiogroup', { name: 'View mode' })
    .getByRole('radio', { name: 'Single' })
    .tap();
  await expectSingle(page, ghosts, panes);
}

test.describe('on a phone', { tag: ['@touch', '@phone'] }, () => {
  test('the Compare chip flies both picks in and Back flies them home', async ({ page }) => {
    const { ghosts, tiles } = await openTouchGrid(page, 2);

    await bulkBar(page).getByRole('button', { name: 'Compare selected', exact: true }).tap();
    const panes = await expectEntry(page, ghosts, tiles);

    await closeTouch(page);
    await expectExit(page, ghosts, panes);
  });

  test('Single flies the focused pick back into the loupe', async ({ page }) => {
    const { ghosts, tiles } = await openTouchGrid(page, 2);

    await bulkBar(page).getByRole('button', { name: 'Compare selected', exact: true }).tap();
    const panes = await expectEntry(page, ghosts, tiles);

    await singleTouch(page, ghosts, panes);
  });
});

test.describe('on a tablet', { tag: ['@touch', '@tablet'] }, () => {
  test('the Survey chip flies every pick in and Back flies them home', async ({ page }) => {
    const { ghosts, tiles } = await openTouchGrid(page, 3);

    await bulkBar(page).getByRole('button', { name: 'Survey selected', exact: true }).tap();
    const panes = await expectEntry(page, ghosts, tiles);

    await closeTouch(page);
    await expectExit(page, ghosts, panes);
  });

  test('Single flies the focused pick back into the loupe', async ({ page }) => {
    const { ghosts, tiles } = await openTouchGrid(page, 3);

    await bulkBar(page).getByRole('button', { name: 'Survey selected', exact: true }).tap();
    const panes = await expectEntry(page, ghosts, tiles);

    await singleTouch(page, ghosts, panes);
  });
});
