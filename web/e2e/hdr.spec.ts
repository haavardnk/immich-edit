import { expect, test, type Page } from '@playwright/test';
import { ASSET_ID, gotoAsset, installMocks, type PreviewRequest } from './helpers';
import { mockLibrary } from './touchShell';

interface HdrSent {
  enabled: boolean;
  headroom_stops: number;
}

type HdrPreview = PreviewRequest & { hdr?: boolean; hdr_range?: boolean; clip_warn?: boolean };

const BINS = Array.from({ length: 256 }, (_, i) => 200 + Math.round(150 * Math.sin(i / 20)));

const HDR_META = {
  is_raw: true,
  histogram: { r: BINS, g: BINS, b: BINS, l: BINS },
  hdr_histogram: {
    bins: [...Array<number>(48).fill(40), ...Array<number>(16).fill(4)],
    headroom_stops: 2
  }
};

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

test('show hdr range paints on the server and trades places with clipping', async ({ page }) => {
  const requests: HdrPreview[] = [];
  await installMocks(page, { previewMeta: HDR_META, onPreview: (req) => requests.push(req) });
  await emulateHdrScreen(page);
  await gotoAsset(page);

  await page.getByRole('button', { name: 'HDR', exact: true }).click();
  await page.getByLabel('Enable HDR').check();
  await expect(page.locator('[data-hdr-badge]')).toBeVisible();
  const range = page.getByLabel('Show HDR range');
  const legend = page.getByTestId('hdr-range-legend');
  await expect(legend).toHaveCount(0);

  await range.check();
  await expect.poll(() => requests.at(-1)?.hdr_range).toBe(true);
  await expect(legend).toBeVisible();
  await expect(legend).toHaveText(/SDR\s*\+0–1\s*\+1–2\s*Limit/);
  await expect(legend).toHaveAttribute('data-corner', 'bl');
  await expect(page.locator('[data-hdr-badge]')).toHaveCount(0);

  await page.keyboard.press('s');
  await expect(page.getByTestId('floating-scope').getByTestId('histogram-hdr-zone')).toBeVisible();

  await page.getByRole('button', { name: 'More editor actions' }).click();
  await expect(page.getByRole('button', { name: 'HDR range overlay' })).toHaveAttribute(
    'aria-pressed',
    'true'
  );
  await page.getByRole('button', { name: 'Clipping overlay' }).click();
  await expect.poll(() => requests.at(-1)?.hdr_range).toBe(false);
  await expect(range).not.toBeChecked();
  await expect(legend).toHaveCount(0);

  await page.keyboard.press('Shift+J');
  await expect(range).toBeChecked();
  await expect.poll(() => requests.at(-1)?.clip_warn).toBe(false);
  await page.getByLabel('Enable HDR').uncheck();
  await expect(legend).toHaveCount(0);
  await expect(page.getByTestId('histogram-hdr-zone')).toHaveCount(0);
  await expect.poll(() => requests.at(-1)?.hdr_range).toBe(false);
});

async function rangeByTouch(page: Page, corner: string): Promise<void> {
  await page.getByRole('tab', { name: 'HDR', exact: true }).tap();
  await page.getByLabel('Enable HDR').tap();
  const row = page.locator('[data-hdr-range-toggle]');
  await expect.poll(async () => (await row.boundingBox())?.height ?? 0).toBeGreaterThanOrEqual(44);
  await page.getByLabel('Show HDR range').tap();
  await expect(page.getByTestId('hdr-range-legend')).toHaveAttribute('data-corner', corner);
}

async function hdrByTouch(page: Page): Promise<void> {
  const requests: HdrPreview[] = [];
  await mockLibrary(page, {
    previewMeta: HDR_META,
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

  test('show hdr range puts its legend clear of the bars', async ({ page }) => {
    await mockLibrary(page, { previewMeta: HDR_META });
    await page.goto(`/assets/${ASSET_ID}`);
    await expect(page.getByRole('slider', { name: 'Exposure' })).toBeVisible();
    const viewport = page.viewportSize();
    const phone = (viewport?.width ?? 0) < 600;
    await rangeByTouch(page, phone ? 'tl' : 'bl');
  });
});

test.describe('hdr in phone landscape', { tag: ['@touch', '@phone'] }, () => {
  test.use({ viewport: { width: 852, height: 393 } });

  test('the light group holds the hdr view', async ({ page }) => {
    await hdrByTouch(page);
  });

  test('show hdr range keeps its legend at the bottom', async ({ page }) => {
    await mockLibrary(page, { previewMeta: HDR_META });
    await page.goto(`/assets/${ASSET_ID}`);
    await expect(page.getByRole('slider', { name: 'Exposure' })).toBeVisible();
    await rangeByTouch(page, 'bl');
  });
});
