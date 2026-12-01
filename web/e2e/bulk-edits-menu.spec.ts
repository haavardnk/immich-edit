import { expect, test, type Locator, type Page } from '@playwright/test';
import { bulkBar, glideTo, openBulkEdits, pick } from './browse';
import {
  asVideo,
  installMocks,
  jobsPanel,
  numberedAssets,
  openFilters,
  type MockAssetSummary
} from './helpers';

const [SOURCE, SECOND, THIRD] = numberedAssets(3) as [
  MockAssetSummary,
  MockAssetSummary,
  MockAssetSummary
];
if (!SOURCE || !SECOND || !THIRD) throw new Error('missing assets');

async function openPhotos(page: Page): Promise<void> {
  await installMocks(page, {
    assets: [SOURCE, SECOND, THIRD],
    edits: [{ id: SOURCE.id, hash: 'h1', updated_at: '2024-05-01T00:00:00Z' }],
    presets: [{ id: 'preset-warm', name: 'Warm', group_name: null, manifest: { ops: {} } }]
  });
  await page.goto('/photos');
}

function presetFlyout(page: Page): Locator {
  return page
    .locator('[data-popover-content]')
    .filter({ has: page.getByRole('textbox', { name: 'Search presets' }) });
}

function rows(menu: Locator): Locator {
  return menu.locator('[data-menu-row]');
}

test('the edits menu shows only the rows that apply to the selection', async ({ page }) => {
  await openPhotos(page);
  await pick(page, SECOND.originalFileName);
  await pick(page, THIRD.originalFileName);
  const menu = await openBulkEdits(page);
  await expect(bulkBar(page).getByRole('button', { name: 'Edits', exact: true })).toHaveAttribute(
    'aria-expanded',
    'true'
  );

  await expect(rows(menu)).toHaveText(['Apply preset…', "Create virtual copies Ctrl+'"]);
  await page.keyboard.press('Escape');
  await expect(menu).toBeHidden();

  await bulkBar(page).getByRole('button', { name: 'Clear selection' }).click();
  await pick(page, SOURCE.originalFileName);
  const single = await openBulkEdits(page);
  await expect(rows(single)).toHaveText([
    'Apply preset…',
    'Copy edits Ctrl+C',
    'Reset edits',
    "Create virtual copy Ctrl+'"
  ]);
  await expect(single.getByRole('button', { name: 'Paste edits' })).toHaveCount(0);
  await expect(single.getByRole('button', { name: 'Paste only…' })).toHaveCount(0);
});

test('copy from one edited photo, then paste from the menu onto a selection', async ({ page }) => {
  await openPhotos(page);
  await pick(page, SOURCE.originalFileName);
  let menu = await openBulkEdits(page);
  await menu.getByRole('button', { name: 'Copy edits', exact: true }).click();
  const copy = page.getByRole('dialog', { name: 'Copy settings' });
  await copy.getByRole('button', { name: 'Copy', exact: true }).click();
  await expect(copy).toBeHidden();

  await bulkBar(page).getByRole('button', { name: 'Clear selection' }).click();
  await expect(bulkBar(page)).toBeHidden();
  await pick(page, SECOND.originalFileName);
  await pick(page, THIRD.originalFileName);
  menu = await openBulkEdits(page);
  const paste = menu.getByRole('button', { name: 'Paste edits', exact: true });
  await expect(paste).toContainText('IMG_0001.ARW');
  await expect(paste).toContainText(/(Ctrl\+|⌘)V/);
  await expect(menu.getByRole('button', { name: 'Copy edits', exact: true })).toHaveCount(0);
  const job = page.waitForRequest((r) => r.method() === 'POST' && r.url().endsWith('/api/jobs'));
  await paste.click();
  const sent = (await job).postDataJSON() as { kind: string; asset_ids: string[] };
  expect(sent.kind).toBe('paste_edits');
  expect(sent.asset_ids.sort()).toEqual([SECOND.id, THIRD.id].sort());
  await expect(menu).toBeHidden();
});

test('apply preset opens beside the menu and starting it shows a job toast', async ({ page }) => {
  await openPhotos(page);
  await pick(page, SECOND.originalFileName);
  await pick(page, THIRD.originalFileName);
  const menu = await openBulkEdits(page);
  const apply = menu.getByRole('button', { name: 'Apply preset…', exact: true });
  await apply.click();
  const flyout = presetFlyout(page);
  await expect(flyout).toContainText('2 photos');
  await expect(apply).toHaveAttribute('aria-expanded', 'true');
  await expect
    .poll(async () => {
      const side = (await flyout.boundingBox())!;
      const list = (await menu.boundingBox())!;
      return side.x >= list.x + list.width - 1 || side.x + side.width <= list.x + 1;
    })
    .toBe(true);

  await page.keyboard.press('Escape');
  await expect(flyout).toBeHidden();
  await expect(menu).toBeVisible();

  await apply.click();
  await expect(flyout.getByRole('textbox', { name: 'Search presets' })).toBeFocused();
  await flyout.getByRole('button', { name: 'Warm', exact: true }).click();
  await expect(menu).toBeVisible();
  await flyout.getByRole('button', { name: 'Apply Warm to 2' }).click();
  await expect(menu).toBeHidden();
  await expect(flyout).toBeHidden();
  await expect(page.getByTestId('job-toast-outcome')).toBeVisible();
  await expect(jobsPanel(page)).toHaveCount(0);
  await page.getByRole('button', { name: 'Details', exact: true }).click();
  await expect(jobsPanel(page)).toBeVisible();
  await expect(page.getByTestId('job-toast-outcome')).toHaveCount(0);
});

test('choosing a preset slides its options in above a single footer border', async ({ page }) => {
  await openPhotos(page);
  await pick(page, SECOND.originalFileName);
  const menu = await openBulkEdits(page);
  await menu.getByRole('button', { name: 'Apply preset…', exact: true }).click();
  const flyout = presetFlyout(page);
  const warm = flyout.getByRole('button', { name: 'Warm', exact: true });
  await expect(warm).toHaveCSS('border-bottom-width', '0px');
  await page.evaluate(() => {
    const slides: number[] = [];
    Reflect.set(window, '__presetSlides', slides);
    const animate = Element.prototype.animate;
    Element.prototype.animate = function (...args: Parameters<Element['animate']>) {
      if (this.querySelector('[aria-label="Preset amount"]')) slides.push(1);
      return animate.apply(this, args);
    };
  });
  const slides = () =>
    page.evaluate(() => (Reflect.get(window, '__presetSlides') as number[]).length);
  const amount = flyout.getByRole('slider', { name: 'Preset amount' });

  await warm.click();
  await expect(amount).toBeVisible();
  await expect.poll(slides).toBeGreaterThan(0);
  const opened = await slides();

  await warm.click();
  await expect(amount).toHaveCount(0);
  expect(await slides()).toBeGreaterThan(opened);
});

test('hovering Apply preset opens it and the next row closes it', async ({ page }) => {
  await openPhotos(page);
  await pick(page, SECOND.originalFileName);
  await pick(page, THIRD.originalFileName);
  const menu = await openBulkEdits(page);
  const flyout = presetFlyout(page);

  await glideTo(page, menu.getByRole('button', { name: 'Apply preset…', exact: true }), 0.3);
  await expect(flyout).toBeVisible();
  await expect(flyout.getByRole('textbox', { name: 'Search presets' })).not.toBeFocused();

  await glideTo(page, menu.getByRole('button', { name: /^Create virtual copies/ }), 0.3);
  await expect(flyout).toHaveCount(0);
  await expect(menu).toBeVisible();
});

test('a narrow window opens the same edits menu from the selection bar', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 900 });
  await openPhotos(page);
  await openFilters(page);
  await pick(page, SOURCE.originalFileName);
  await pick(page, THIRD.originalFileName);
  const menu = await openBulkEdits(page);
  await expect(rows(menu)).toHaveCount(3);

  const job = page.waitForRequest((r) => r.method() === 'POST' && r.url().endsWith('/api/jobs'));
  await menu.getByRole('button', { name: 'Reset edits' }).click();
  expect(((await job).postDataJSON() as { kind: string }).kind).toBe('reset_edits');
  await expect(menu).toBeHidden();
  await expect(page.locator('[data-popover-content]')).toHaveCount(0);
});

test('create virtual copy in the edits menu copies every selected photo', async ({ page }) => {
  await openPhotos(page);
  await pick(page, SECOND.originalFileName);
  await pick(page, THIRD.originalFileName);
  const posted: string[] = [];
  page.on('request', (r) => {
    const match = /\/api\/assets\/([^/]+)\/copies$/.exec(r.url());
    if (match && r.method() === 'POST') posted.push(match[1] ?? '');
  });

  const menu = await openBulkEdits(page);
  await menu.getByRole('button', { name: 'Create virtual copies', exact: true }).click();
  await expect(menu).toBeHidden();
  await expect.poll(() => [...posted].sort()).toEqual([SECOND.id, THIRD.id].sort());
  await expect(bulkBar(page).getByRole('button', { name: /^Create virtual cop/ })).toHaveCount(0);
});

test('a video selection locks the edits menu and says why', async ({ page }) => {
  const video = asVideo(SECOND);
  await installMocks(page, { assets: [SOURCE, video] });
  await page.goto('/photos');
  await pick(page, video.originalFileName);

  const edits = bulkBar(page).getByRole('button', { name: 'Edits', exact: true });
  await expect(edits).toBeDisabled();
  await edits.hover({ force: true });
  await expect(page.getByText('Videos cannot be edited.', { exact: true })).toBeVisible();
  await expect(page.locator('[data-menu-row]')).toHaveCount(0);
});
