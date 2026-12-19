import { expect, test, type Locator, type Page, type Request } from '@playwright/test';
import { bulkBar, openBulkExport, pick } from './browse';
import { openExportTab, unfoldExport } from './exportSections';
import { ASSET_ID, gotoAsset, installMocks, numberedAssets } from './helpers';
import { mockLibrary } from './touchShell';

const SHOWN = 'SDR viewers see the normal photo; HDR screens show the highlights.';

function sentHdr(request: Request): unknown {
  const url = new URL(request.url());
  if (url.searchParams.has('hdr')) return url.searchParams.get('hdr') === 'true';
  return (request.postDataJSON() as { hdr?: unknown } | null)?.hdr;
}

function hdrRow(scope: Locator): Locator {
  return scope.locator('[data-export-hdr]');
}

async function turnHdrOn(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'HDR', exact: true }).click();
  await page.getByLabel('Enable HDR').check();
}

test('an hdr photo exports a gain map or pq until cleared or the format has neither', async ({
  page
}) => {
  const sent: unknown[] = [];
  await installMocks(page, { previewMeta: { is_raw: true } });
  page.on('request', (request) => {
    if (/\/api\/assets\/[^/]+\/export(\?|$)/.test(request.url())) sent.push(sentHdr(request));
  });
  await gotoAsset(page);
  await turnHdrOn(page);
  const panel = await openExportTab(page);

  const box = panel.getByLabel('Include HDR');
  await expect(box).toBeChecked();
  await expect(hdrRow(panel)).toContainText('Include HDR · gain map');
  await expect(panel.locator('[data-export-hdr-caption]')).toHaveText(SHOWN);
  await panel.getByRole('button', { name: 'File', exact: true }).click();
  await expect(panel.getByRole('button', { name: /^File .* · HDR$/ })).toBeVisible();
  await panel.getByRole('button', { name: /^File / }).click();

  await panel.getByRole('button', { name: /Export JPEG/ }).click();
  await expect.poll(() => sent.at(-1)).toBe(true);

  await box.uncheck();
  await expect(panel.locator('[data-export-hdr-caption]')).toHaveCount(0);
  await panel.getByRole('button', { name: /Export JPEG/ }).click();
  await expect.poll(() => sent.at(-1)).toBe(false);

  await box.check();
  await panel.getByRole('combobox', { name: 'Format' }).click();
  await page.getByRole('option', { name: 'PNG', exact: true }).click();
  await expect(box).toBeDisabled();
  await expect(box).toBeChecked();
  await expect(hdrRow(panel)).toContainText('Include HDR (not with PNG)');
  await expect(panel.locator('[data-export-hdr-caption]')).toHaveCount(0);

  await panel.getByRole('combobox', { name: 'Format' }).click();
  await page.getByRole('option', { name: 'AVIF', exact: true }).click();
  await expect(box).toBeEnabled();
  await expect(hdrRow(panel)).toContainText('Include HDR · PQ');
  await expect(panel.locator('[data-export-hdr-caption]')).toHaveText(
    'HDR photos export as Rec.2020 PQ. SDR screens tone-map them, so check the result there.'
  );
  await panel.getByRole('button', { name: /Export AVIF/ }).click();
  await expect.poll(() => sent.at(-1)).toBe(true);
});

test('a photo with hdr off says its export stays sdr', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);
  const panel = await openExportTab(page);

  await expect(panel.getByLabel('Include HDR')).toBeChecked();
  await expect(panel.locator('[data-export-hdr-caption]')).toHaveText(
    'This photo has HDR off, so it exports SDR.'
  );
  await panel.getByRole('button', { name: 'File', exact: true }).click();
  await expect(panel.getByRole('button', { name: /^File JPEG .* Metadata All$/ })).toBeVisible();
});

test('a batch says each photo follows its own hdr and sends the choice', async ({ page }) => {
  const bodies: unknown[] = [];
  await installMocks(page, { assets: numberedAssets(2) });
  page.on('request', (request) => {
    if (request.method() === 'POST' && /\/api\/jobs$/.test(new URL(request.url()).pathname)) {
      bodies.push((request.postDataJSON() as { params?: { hdr?: unknown } }).params?.hdr);
    }
  });
  await page.goto('/photos');
  await pick(page, 'IMG_0001.ARW');
  await pick(page, 'IMG_0002.ARW');
  await expect(bulkBar(page).getByText('2 selected')).toBeVisible();
  const panel = await openBulkExport(page);
  await unfoldExport(panel);

  await expect(panel.locator('[data-export-hdr-caption]')).toHaveText(
    'Photos with HDR on export HDR; the rest export SDR.'
  );
  await panel.getByLabel('Include HDR').uncheck();
  await panel.getByRole('button', { name: 'Download 2 as JPEG ZIP' }).click();
  await expect.poll(() => bodies.at(-1)).toBe(false);
});

async function exportHdrByTouch(page: Page): Promise<void> {
  await mockLibrary(page, { previewMeta: { is_raw: true } });
  await page.goto(`/assets/${ASSET_ID}`);
  await expect(page.getByRole('slider', { name: 'Exposure' })).toBeVisible();
  await page.getByRole('tab', { name: 'HDR', exact: true }).tap();
  await page.getByLabel('Enable HDR').tap();
  await expect(page.getByLabel('Enable HDR')).toBeChecked();

  await page.getByRole('button', { name: 'Share', exact: true }).tap();
  const dialog = page.getByRole('dialog', { name: 'Export' });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByText('JPEG · 90 · sRGB · HDR', { exact: true })).toBeVisible();
  await dialog.getByRole('region', { name: 'File' }).getByRole('button').first().tap();

  const row = hdrRow(dialog)
    .locator('div')
    .filter({ has: page.getByLabel('Include HDR') });
  expect((await row.first().boundingBox())?.height ?? 0).toBeGreaterThanOrEqual(44);
  await expect(dialog.locator('[data-export-hdr-caption]')).toHaveText(SHOWN);
  await dialog.getByLabel('Include HDR').tap();
  await expect(dialog.getByText('JPEG · 90 · sRGB', { exact: true })).toBeVisible();
  await expect(dialog.locator('[data-export-hdr-caption]')).toHaveCount(0);
}

for (const device of ['phone', 'tablet'] as const) {
  test.describe(`hdr export on a ${device}`, { tag: ['@touch', `@${device}`] }, () => {
    test('the sheet offers hdr for a photo that has it', async ({ page }) => {
      await exportHdrByTouch(page);
    });
  });
}

test.describe('hdr export in phone landscape', { tag: ['@touch', '@phone'] }, () => {
  test.use({ viewport: { width: 852, height: 393 } });

  test('the sheet offers hdr for a photo that has it', async ({ page }) => {
    await exportHdrByTouch(page);
  });
});
