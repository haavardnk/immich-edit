import { expect, test, type Page } from '@playwright/test';
import { ASSET_ID, gotoAsset, installMocks, type PreviewRequest } from './helpers';
import { mockLibrary } from './touchShell';

interface HdrSent {
  enabled: boolean;
  headroom_stops: number;
}

type HdrPreview = PreviewRequest & { hdr?: boolean };

function lastHdr(requests: HdrPreview[]): HdrSent | undefined {
  return (requests.at(-1)?.edits as { hdr?: HdrSent } | undefined)?.hdr;
}

async function emulateHdrScreen(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const native = window.matchMedia.bind(window);
    window.matchMedia = (query: string): MediaQueryList => {
      if (!query.includes('dynamic-range: high')) return native(query);
      const quiet = (): void => {};
      return {
        matches: true,
        media: query,
        onchange: null,
        addEventListener: quiet,
        removeEventListener: quiet,
        addListener: quiet,
        removeListener: quiet,
        dispatchEvent: () => false
      };
    };
  });
}

test('hdr turns on, opens its limit, saves with the photo and resets', async ({ page }) => {
  const requests: HdrPreview[] = [];
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    previewMeta: { is_raw: true },
    onPreview: (req) => requests.push(req),
    onSave: (body) => saves.push(body)
  });
  await gotoAsset(page);

  await page.getByRole('button', { name: 'HDR', exact: true }).click();
  const toggle = page.getByLabel('Enable HDR');
  const limit = page.getByRole('slider', { name: 'HDR Limit', exact: true });
  await expect(toggle).not.toBeChecked();
  await expect(limit).toHaveCount(0);

  await toggle.check();
  await expect(limit).toBeVisible();
  await expect.poll(() => lastHdr(requests)?.enabled).toBe(true);
  await expect(page.locator('[data-hdr-sdr="screen"]')).toHaveText(
    'This screen shows SDR, so the preview does too. Exports keep the HDR.'
  );
  await expect(page.locator('[data-hdr-flat]')).toHaveCount(0);
  await expect(page.locator('[data-hdr-badge]')).toHaveCount(0);
  expect(requests.at(-1)?.hdr).toBe(false);

  await limit.fill('3');
  await expect.poll(() => lastHdr(requests)?.headroom_stops).toBe(3);
  await expect
    .poll(() => saves.some((s) => JSON.stringify(s).includes('"headroom_stops":3')))
    .toBe(true);

  await page.getByRole('button', { name: 'Reset HDR', exact: true }).click();
  await expect(toggle).not.toBeChecked();
  await expect(limit).toHaveCount(0);
  await expect.poll(() => lastHdr(requests)).toEqual({ enabled: false, headroom_stops: 2 });
});

test('an hdr screen previews hdr from the server and shows the badge', async ({ page }) => {
  const requests: HdrPreview[] = [];
  await installMocks(page, {
    previewMeta: { is_raw: false },
    onPreview: (req) => requests.push(req)
  });
  await emulateHdrScreen(page);
  await gotoAsset(page);

  await page.getByRole('button', { name: 'HDR', exact: true }).click();
  await page.getByLabel('Enable HDR').check();
  await expect.poll(() => requests.at(-1)?.hdr).toBe(true);
  await expect(page.locator('[data-hdr-badge]')).toBeVisible();
  await expect(page.locator('[data-hdr-sdr]')).toHaveCount(0);
  await expect(page.locator('[data-hdr-flat]')).toBeVisible();

  await page.getByLabel('Enable HDR').uncheck();
  await expect.poll(() => requests.at(-1)?.hdr).toBe(false);
  await expect(page.locator('[data-hdr-badge]')).toHaveCount(0);
});

async function hdrByTouch(page: Page): Promise<void> {
  const requests: HdrPreview[] = [];
  await mockLibrary(page, {
    previewMeta: { is_raw: true },
    onPreview: (req) => requests.push(req)
  });
  await page.goto(`/assets/${ASSET_ID}`);
  await expect(page.getByRole('slider', { name: 'Exposure' })).toBeVisible();
  await page.getByRole('tab', { name: 'HDR', exact: true }).tap();
  const toggle = page.getByLabel('Enable HDR');
  await expect(toggle).toBeVisible();
  const row = page.locator('[data-hdr-toggle]');
  expect((await row.boundingBox())?.height ?? 0).toBeGreaterThanOrEqual(44);

  await toggle.tap();
  await expect(toggle).toBeChecked();
  await expect(page.getByRole('slider', { name: 'HDR Limit', exact: true })).toBeVisible();
  await expect.poll(() => lastHdr(requests)?.enabled).toBe(true);
}

test.describe('hdr on touch', { tag: '@touch' }, () => {
  test('the light group holds the hdr view', async ({ page }) => {
    await hdrByTouch(page);
  });
});

test.describe('hdr in phone landscape', { tag: ['@touch', '@phone'] }, () => {
  test.use({ viewport: { width: 852, height: 393 } });

  test('the light group holds the hdr view', async ({ page }) => {
    await hdrByTouch(page);
  });
});
