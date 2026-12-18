import { expect, test, type Page } from '@playwright/test';
import { emulateHdrScreen } from './hdrScreen';
import { ASSET_ID, gotoAsset, installMocks, type PreviewRequest } from './helpers';
import { mockLibrary } from './touchShell';

interface HdrSent {
  enabled?: boolean;
  headroom_stops?: number;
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
  await expect.poll(() => lastHdr(requests)).toEqual({});
});

const HDR_FILE_META = { is_raw: false, source_hdr: { kind: 'gain_map', headroom_stops: 2.57 } };

test('an hdr file opens with hdr on at its own headroom and resets back on', async ({ page }) => {
  const requests: HdrPreview[] = [];
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    previewMeta: HDR_FILE_META,
    onPreview: (req) => requests.push(req),
    onSave: (body) => saves.push(body)
  });
  await emulateHdrScreen(page);
  await gotoAsset(page);

  await page.getByRole('button', { name: 'HDR', exact: true }).click();
  const toggle = page.getByLabel('Enable HDR');
  const caption = page.locator('[data-hdr-file="gain_map"]');
  const limit = page.getByRole('slider', { name: 'HDR Limit', exact: true });
  await expect(toggle).toBeChecked();
  await expect(caption).toHaveText('This photo is HDR. The file reaches +2.6 stops.');
  await expect(limit).toHaveValue('2.6');
  await expect(page.locator('[data-hdr-flat]')).toHaveCount(0);
  await expect(page.locator('[data-hdr-badge]')).toBeVisible();
  await expect.poll(() => requests.at(-1)?.hdr).toBe(true);
  const reset = page.getByRole('button', { name: 'Reset HDR', exact: true });
  await expect(reset).toBeDisabled();

  await toggle.uncheck();
  await expect(caption).toHaveText(
    "This photo is HDR. Off, it shows and exports the file's SDR version."
  );
  await expect(limit).toHaveCount(0);
  await expect.poll(() => lastHdr(requests)).toEqual({ enabled: false });
  await expect.poll(() => requests.at(-1)?.hdr).toBe(false);
  await expect
    .poll(() => saves.some((s) => JSON.stringify(s).includes('"enabled":false')))
    .toBe(true);

  await reset.click();
  await expect(toggle).toBeChecked();
  await expect(limit).toHaveValue('2.6');
  await expect.poll(() => lastHdr(requests)).toEqual({});
});

test('an hdr file previews as hdr from its first frame', async ({ page }) => {
  const requests: HdrPreview[] = [];
  await installMocks(page, {
    previewMeta: { ...HDR_META, ...HDR_FILE_META },
    onPreview: (req) => requests.push(req)
  });
  await emulateHdrScreen(page);
  await gotoAsset(page);

  const base = () => requests.filter((req) => req.lane === 'base');
  await expect.poll(() => base().at(-1)?.hdr).toBe(true);
  expect(base()[0]?.hdr).toBe(false);
  await expect(page.getByTestId('histogram-hdr-zone')).toBeVisible();
  await expect(page.locator('[data-hdr-badge]')).toBeVisible();
});

test('a pq file says its sdr comes from the profile tone curve', async ({ page }) => {
  await installMocks(page, {
    previewMeta: { is_raw: false, source_hdr: { kind: 'pq', headroom_stops: 3.2 } }
  });
  await gotoAsset(page);

  await page.getByRole('button', { name: 'HDR', exact: true }).click();
  await expect(page.getByLabel('Enable HDR')).toBeChecked();
  await expect(page.locator('[data-hdr-file="pq"]')).toHaveText(
    'This file is PQ HDR with no SDR version, so its SDR uses the Camera Profile tone curve.'
  );
  await expect(page.locator('[data-hdr-sdr="screen"]')).toBeVisible();
  await expect(page.getByRole('slider', { name: 'HDR Limit', exact: true })).toHaveValue('3.2');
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

async function pickScope(page: Page, label: string): Promise<void> {
  await page.getByRole('combobox', { name: 'Scope', exact: true }).click();
  await page.getByRole('option', { name: label, exact: true }).click();
}

test('the scopes show light above white while hdr is on', async ({ page }) => {
  await installMocks(page, { previewMeta: HDR_META, scopeHeadroom: 2 });
  await emulateHdrScreen(page);
  await gotoAsset(page);
  await pickScope(page, 'Waveform');
  const waveform = page.getByRole('img', { name: 'Waveform' });
  await expect(waveform).toBeVisible();
  await expect(waveform.getByTestId('waveform-hdr-band')).toHaveCount(0);

  await page.getByRole('button', { name: 'HDR', exact: true }).click();
  await page.getByLabel('Enable HDR').check();
  const band = waveform.getByTestId('waveform-hdr-band');
  await expect(band).toBeVisible();
  await expect(waveform.getByText('+1', { exact: true })).toBeVisible();
  await expect(waveform.getByText('+2', { exact: true })).toBeVisible();
  const hundred = waveform.getByText('100', { exact: true });
  await expect
    .poll(() =>
      hundred.evaluate((el) => {
        const plot = el.parentElement?.getBoundingClientRect();
        return (el.getBoundingClientRect().top - (plot?.top ?? 0)) / (plot?.height ?? 1);
      })
    )
    .toBeGreaterThan(0.2);
  const scale = waveform.locator('svg > g').last();
  expect(await scale.evaluate((el) => getComputedStyle(el).transitionDuration)).not.toBe('0s');

  await pickScope(page, 'Parade');
  await expect(
    page.getByRole('img', { name: 'RGB parade' }).getByTestId('waveform-hdr-band')
  ).toBeVisible();
  await pickScope(page, 'Vectorscope');
  await expect(page.getByTestId('vectorscope-above-white')).toHaveText('Above white');

  await pickScope(page, 'Waveform');
  await page.keyboard.press('s');
  const floating = page.getByTestId('floating-scope');
  await expect(floating).toHaveAccessibleName('Waveform overlay');
  await expect(floating.getByTestId('waveform-hdr-band')).toBeVisible();

  await page.getByLabel('Enable HDR').uncheck();
  await expect(page.getByTestId('waveform-hdr-band')).toHaveCount(0);
  await expect(waveform.getByText('+1', { exact: true })).toHaveCount(0);
});

async function rangeByTouch(page: Page, corner: string): Promise<void> {
  await page.getByRole('tab', { name: 'HDR', exact: true }).tap();
  await page.getByLabel('Enable HDR').tap();
  const row = page.locator('[data-hdr-range-toggle]');
  await expect.poll(async () => (await row.boundingBox())?.height ?? 0).toBeGreaterThanOrEqual(44);
  await page.getByLabel('Show HDR range').tap();
  await expect(page.getByTestId('hdr-range-legend')).toHaveAttribute('data-corner', corner);
}

async function hdrFileByTouch(page: Page): Promise<void> {
  await mockLibrary(page, { previewMeta: HDR_FILE_META });
  await page.goto(`/assets/${ASSET_ID}`);
  await expect(page.getByRole('slider', { name: 'Exposure' })).toBeVisible();
  await page.getByRole('tab', { name: 'HDR', exact: true }).tap();
  await expect(page.getByLabel('Enable HDR')).toBeChecked();
  await expect(page.locator('[data-hdr-file="gain_map"]')).toHaveText(
    'This photo is HDR. The file reaches +2.6 stops.'
  );
  await expect(page.getByRole('slider', { name: 'HDR Limit', exact: true })).toHaveValue('2.6');
}

async function scopeBandByTouch(page: Page): Promise<void> {
  await mockLibrary(page, { previewMeta: HDR_META, scopeHeadroom: 2 });
  await page.goto(`/assets/${ASSET_ID}`);
  await expect(page.getByRole('slider', { name: 'Exposure' })).toBeVisible();
  await page.getByRole('button', { name: 'More editor actions' }).tap();
  await page.getByRole('button', { name: 'Histogram', exact: true }).tap();
  const floating = page.getByTestId('floating-scope');
  await expect(floating).toHaveAccessibleName('Histogram overlay');
  await floating.tap();
  await expect(floating).toHaveAccessibleName('Waveform overlay');
  await expect(floating.getByTestId('waveform-hdr-band')).toHaveCount(0);
  await page.getByRole('tab', { name: 'HDR', exact: true }).tap();
  await page.getByLabel('Enable HDR').tap();
  await page.getByLabel('Show HDR range').tap();
  await expect(page.getByTestId('hdr-range-legend')).toBeVisible();
  await expect(floating.getByTestId('waveform-hdr-band')).toBeVisible();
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

  test('an hdr file opens with hdr on and its caption', async ({ page }) => {
    await hdrFileByTouch(page);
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

test.describe('hdr scopes on a phone', { tag: ['@touch', '@phone'] }, () => {
  test('the floating waveform shows light above white', async ({ page }) => {
    await scopeBandByTouch(page);
  });
});

test.describe('hdr in phone landscape', { tag: ['@touch', '@phone'] }, () => {
  test.use({ viewport: { width: 852, height: 393 } });

  test('the light group holds the hdr view', async ({ page }) => {
    await hdrByTouch(page);
  });

  test('an hdr file opens with hdr on and its caption', async ({ page }) => {
    await hdrFileByTouch(page);
  });

  test('the floating waveform shows light above white', async ({ page }) => {
    await scopeBandByTouch(page);
  });

  test('show hdr range keeps its legend at the bottom', async ({ page }) => {
    await mockLibrary(page, { previewMeta: HDR_META });
    await page.goto(`/assets/${ASSET_ID}`);
    await expect(page.getByRole('slider', { name: 'Exposure' })).toBeVisible();
    await rangeByTouch(page, 'bl');
  });
});
