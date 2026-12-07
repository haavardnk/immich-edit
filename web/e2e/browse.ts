import { expect, type Locator, type Page } from '@playwright/test';
import { HOVER_CLOSE_MS } from '../src/lib/components/popoverTiming';
import { restingBox } from './animations';
import { ASSET_SUMMARY, installMocks } from './helpers';

export async function openBrowse(page: Page, layout?: 'desktop' | 'touch'): Promise<void> {
  await installMocks(page);
  await page.goto('/photos');
  if (layout) await expect(page.locator('html')).toHaveAttribute('data-layout', layout);
  await expect(page.getByRole('link', { name: ASSET_SUMMARY.originalFileName })).toBeVisible();
}

export function tile(page: Page, name: string): Locator {
  return page.locator(`[role="group"][data-name="${name}"]`);
}

export async function pick(page: Page, name: string): Promise<void> {
  await tile(page, name).hover();
  await tile(page, name).getByRole('button', { name: 'Select', exact: true }).click();
}

export function bulkBar(page: Page): Locator {
  return page.getByRole('toolbar', { name: 'Selection actions' });
}

export function bulkCullBar(page: Page): Locator {
  return page.getByRole('toolbar', { name: 'Culling' });
}

export async function openBulkExport(page: Page): Promise<Locator> {
  await bulkBar(page).getByRole('button', { name: 'Export selected photos' }).click();
  const panel = page.getByRole('complementary', { name: 'Export', exact: true });
  await expect(panel).toBeVisible();
  return panel;
}

export async function openBulkOrganise(page: Page): Promise<Locator> {
  await bulkBar(page).getByRole('button', { name: 'Organise', exact: true }).click();
  const menu = page.getByRole('group', { name: 'Organise', exact: true });
  await expect(menu).toBeVisible();
  return menu;
}

export async function openBulkPicker(page: Page, name: 'Albums…' | 'Tags…'): Promise<Locator> {
  const menu = await openBulkOrganise(page);
  await menu.getByRole('button', { name, exact: true }).click();
  const picker = page.locator('[data-bulk-pick]');
  await expect(picker).toBeVisible();
  return picker;
}

export async function glideTo(page: Page, target: Locator, x = 0.5): Promise<void> {
  const box = await target.boundingBox();
  if (!box) throw new Error('glide target is not visible');
  await page.mouse.move(box.x + box.width * x, box.y + box.height / 2, { steps: 8 });
}

export const PAST_HOVER_CLOSE_MS = HOVER_CLOSE_MS + 250;

export async function slideTo(page: Page, from: Locator, to: Locator): Promise<void> {
  const start = await restingBox(from);
  const end = await restingBox(to);
  const x = end.x + end.width / 2;
  await page.mouse.move(x, start.y + start.height / 2, { steps: 8 });
  await page.mouse.move(x, end.y + end.height / 2, { steps: 8 });
}

export async function openBulkEdits(page: Page): Promise<Locator> {
  await bulkBar(page).getByRole('button', { name: 'Edits', exact: true }).click();
  const menu = page.getByRole('group', { name: 'Edits', exact: true });
  await expect(menu).toBeVisible();
  return menu;
}

export async function openBulkMetadata(page: Page): Promise<Locator> {
  await bulkBar(page).getByRole('button', { name: 'Metadata', exact: true }).click();
  const menu = page.getByRole('group', { name: 'Metadata', exact: true });
  await expect(menu).toBeVisible();
  return menu;
}

export async function openBulkLocation(page: Page): Promise<Locator> {
  const metadata = await openBulkMetadata(page);
  await metadata.getByRole('button', { name: 'Location…', exact: true }).click();
  const menu = page.getByRole('group', { name: 'Location', exact: true });
  await expect(menu).toBeVisible();
  return menu;
}

export async function openTouchMetadata(page: Page): Promise<Locator> {
  await bulkBar(page).getByRole('button', { name: 'Metadata', exact: true }).tap();
  const sheet = page.getByRole('dialog', { name: 'Metadata' });
  await expect(sheet).toBeVisible();
  return sheet;
}

export async function openTouchLocation(page: Page): Promise<Locator> {
  const metadata = await openTouchMetadata(page);
  await metadata.getByRole('button', { name: 'Location…' }).tap();
  const sheet = page.getByRole('dialog', { name: 'Location' });
  await expect(sheet).toBeVisible();
  return sheet;
}

export async function selectedNames(page: Page): Promise<string[]> {
  return page.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>('[role="group"][data-selected]')]
      .map((node) => node.getAttribute('data-name') ?? '')
      .sort()
  );
}

export function sizeButton(page: Page, size: string): Locator {
  return page.getByRole('button', { name: `Thumbnail size ${size}`, exact: true });
}

export async function pickSort(page: Page, name: string): Promise<void> {
  await page.getByRole('button', { name: /^Sort:/ }).click();
  await page.locator('[data-popover-content]').getByRole('radio', { name, exact: true }).click();
  await page.keyboard.press('Escape');
}

export function loupeToolbar(page: Page): Locator {
  return page.getByRole('navigation', { name: 'Loupe toolbar' });
}

export function cullBar(page: Page): Locator {
  return page.getByRole('navigation', { name: 'Photo actions' });
}

export function loupePhoto(page: Page, name: string): Locator {
  return page.locator('[data-loupe-root]').getByRole('img', { name, exact: true });
}

export function tileNames(page: Page): Promise<string[]> {
  return page
    .getByRole('main')
    .locator('[role="group"][data-name]')
    .evaluateAll((tiles) => tiles.map((el) => el.getAttribute('data-name') ?? ''));
}

export async function editFromGrid(page: Page, id: string): Promise<void> {
  await page
    .locator(`[role="group"] a[aria-label="Edit"][href^="/assets/${id}?"]`)
    .first()
    .evaluate((el) => (el as HTMLAnchorElement).click());
}
