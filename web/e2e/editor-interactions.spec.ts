import { expect, test, type Page } from '@playwright/test';
import { restingBox } from './animations';
import { openExportTab } from './exportSections';
import {
  ASSET_SUMMARY,
  gotoAsset,
  installMocks,
  makePng,
  NEUTRAL_RECORD,
  recordViewPreviews,
  type PreviewRequest
} from './helpers';

const PAST_TOOLTIP_DELAY_MS = 1000;

function exposureSlider(page: import('@playwright/test').Page) {
  return page
    .locator('div.group', {
      has: page.getByRole('button', { name: 'Exposure', exact: true })
    })
    .getByRole('slider');
}

function geometrySlider(page: import('@playwright/test').Page, label: string) {
  return page
    .locator('div.group', { has: page.getByRole('button', { name: label, exact: true }) })
    .getByRole('slider');
}

function lastExposure(requests: PreviewRequest[]): number | null {
  const last = requests.at(-1);
  return last ? (last.edits as { basic: { exposure_ev: number } }).basic.exposure_ev : null;
}

async function pickScope(page: import('@playwright/test').Page, label: string): Promise<void> {
  await page.getByRole('combobox', { name: 'Scope', exact: true }).click();
  await page.getByRole('option', { name: label, exact: true }).click();
}

test('adjusting a slider requests a live preview with the new edit', async ({ page }) => {
  const requests: PreviewRequest[] = [];
  await installMocks(page, { onPreview: (req) => requests.push(req) });
  await gotoAsset(page);

  const slider = exposureSlider(page);
  const row = page.locator('div.group', {
    has: page.getByRole('button', { name: 'Exposure', exact: true })
  });
  await expect(slider).toHaveValue('0');
  await slider.fill('1');

  await expect(
    row.getByRole('button', { name: 'Exposure', exact: true }).locator('[aria-hidden]')
  ).toHaveCount(0);

  await expect
    .poll(() =>
      requests.some((r) => (r.edits as { basic: { exposure_ev: number } }).basic.exposure_ev === 1)
    )
    .toBe(true);
});

test('shift with an arrow key moves a slider by ten steps and exact entry commits a value', async ({
  page
}) => {
  const requests: PreviewRequest[] = [];
  await installMocks(page, { onPreview: (req) => requests.push(req) });
  await gotoAsset(page);

  const slider = exposureSlider(page);
  await slider.focus();
  await slider.press('ArrowRight');
  await expect(page.getByRole('button', { name: 'Edit Exposure value' })).toHaveText('0.05');

  await slider.press('Shift+ArrowRight');
  await expect(page.getByRole('button', { name: 'Edit Exposure value' })).toHaveText('0.55');

  await expect
    .poll(() =>
      requests.some(
        (request) =>
          (request.edits as { basic: { exposure_ev: number } }).basic.exposure_ev === 0.55
      )
    )
    .toBe(true);

  await page.getByRole('button', { name: 'Edit Exposure value' }).click();
  const value = page.getByRole('textbox', { name: 'Exposure value' });
  await value.fill('1.25');
  await value.press('Enter');

  await expect
    .poll(() =>
      requests.some(
        (request) =>
          (request.edits as { basic: { exposure_ev: number } }).basic.exposure_ev === 1.25
      )
    )
    .toBe(true);
  await expect(page.getByRole('button', { name: 'Edit Exposure value' })).toHaveText('1.25');
});

test('holding a section header renders that section bypassed', async ({ page }) => {
  const requests: PreviewRequest[] = [];
  await installMocks(page, { onPreview: (req) => requests.push(req) });
  await gotoAsset(page);

  const bypass = page.getByRole('button', { name: 'Bypass Tone' });
  await expect(bypass).toHaveCount(0);

  await exposureSlider(page).fill('1');
  await expect.poll(() => lastExposure(requests)).toBe(1);

  await bypass.hover();
  await page.mouse.down();
  await expect.poll(() => lastExposure(requests)).toBe(0);
  await expect(page.getByRole('button', { name: 'Edit Exposure value' })).toHaveText('1.00');

  await page.mouse.up();
  await expect.poll(() => lastExposure(requests)).toBe(1);
});

test('capture sharpening toggle is enabled only for raw assets', async ({ page }) => {
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, { previewMeta: { is_raw: true }, onSave: (body) => saves.push(body) });
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Detail', exact: true }).click();
  const toggle = page.getByRole('checkbox', { name: 'Capture Sharpening' });
  await expect(toggle).toBeEnabled();
  await expect(toggle).toBeChecked();

  const boost = page.getByRole('slider', { name: 'Corner Boost' });
  await expect(boost).toBeEnabled();
  await boost.fill('60');
  await expect
    .poll(() => saves.some((s) => JSON.stringify(s).includes('corner_boost":60')))
    .toBe(true);

  await toggle.uncheck();
  await expect
    .poll(() => saves.some((s) => JSON.stringify(s).includes('"capture_sharpen"')))
    .toBe(true);
  await expect(boost).toBeDisabled();

  await page.getByText('Capture Sharpening').click();
  await expect(toggle).toBeChecked();
  await expect(boost).toBeEnabled();
});

test('capture sharpening toggle is disabled for non-raw assets', async ({ page }) => {
  await installMocks(page, { previewMeta: { is_raw: false } });
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Detail', exact: true }).click();
  await expect(page.getByRole('checkbox', { name: 'Capture Sharpening' })).toBeDisabled();
  await expect(page.getByRole('slider', { name: 'Corner Boost' })).toBeDisabled();
});

test('the scopes panel distinguishes loading from absent data', async ({ page }) => {
  let releaseMeta = (): void => {};
  const metaPending = new Promise<void>((resolve) => {
    releaseMeta = resolve;
  });
  await installMocks(page);
  await page.route('**/api/assets/*/preview/meta/*', async (route) => {
    await metaPending;
    await route.fallback();
  });
  await gotoAsset(page);

  await expect(page.getByText('Loading…')).toBeVisible();
  releaseMeta();
  await expect(page.getByText('No data')).toBeVisible();
});

test('scope modes draw from the cached grids and survive a reload', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  await pickScope(page, 'Waveform');
  await expect(page.getByRole('img', { name: 'Waveform' })).toBeVisible();

  await pickScope(page, 'Vectorscope');
  await expect(page.getByRole('img', { name: 'Vectorscope' })).toBeVisible();

  await page.reload();
  await expect(page.getByRole('img', { name: 'Vectorscope' })).toBeVisible();
  await expect(page.getByRole('combobox', { name: 'Scope', exact: true })).toHaveText(
    'Vectorscope'
  );
});

test('pinned scopes stay above the scrolling panels across a reload', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await installMocks(page);
  await gotoAsset(page);

  const scopesToggle = page.getByRole('button', { name: 'Scopes', exact: true });
  const pin = page.getByRole('button', { name: 'Pin scopes' });
  await expect(pin).toHaveAttribute('aria-pressed', 'false');
  await pin.click();
  await expect(pin).toHaveAttribute('aria-pressed', 'true');
  await expect(scopesToggle).toHaveCount(0);

  const list = page.getByRole('button', { name: 'Effects', exact: true });
  await list.scrollIntoViewIfNeeded();
  await expect(pin).toBeInViewport();
  const scroller = page.locator('.scrollbar-hidden').filter({ has: list });
  expect(await scroller.evaluate((element) => element.scrollTop)).toBeGreaterThan(0);

  await page.reload();
  await expect(page.getByRole('button', { name: 'Pin scopes' })).toHaveAttribute(
    'aria-pressed',
    'true'
  );
  await expect(scopesToggle).toHaveCount(0);

  await pin.click();
  await expect(scroller.getByRole('button', { name: 'Scopes', exact: true })).toBeVisible();
});

test('pinned scopes stay expanded when the panel was saved collapsed', async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem('immich-edit:scopes', JSON.stringify({ pinned: true }));
    localStorage.setItem('immich-edit:editorUi', JSON.stringify({ developOpenPanels: [] }));
  });
  await installMocks(page);
  await gotoAsset(page);

  await expect(page.getByRole('button', { name: 'Pin scopes' })).toHaveAttribute(
    'aria-pressed',
    'true'
  );
  await expect(page.getByRole('combobox', { name: 'Scope', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Scopes', exact: true })).toHaveCount(0);
});

test('the scope height resizes by drag and keyboard and persists', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  const status = page.getByRole('status').filter({ hasText: /No data|Loading/ });
  const height = (): Promise<number> =>
    status.evaluate((element) => Math.round(element.getBoundingClientRect().height));
  await expect.poll(height).toBe(128);

  const handle = page.getByRole('slider', { name: 'Resize scopes' });
  await handle.focus();
  await page.keyboard.press('ArrowDown');
  await expect.poll(height).toBe(136);

  const box = await handle.boundingBox();
  if (!box) throw new Error('resize handle has no box');
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2 + 64, { steps: 4 });
  await page.mouse.up();
  await expect.poll(height).toBe(200);

  await page.reload();
  await expect.poll(height).toBe(200);
  await expect(page.getByRole('slider', { name: 'Resize scopes' })).toHaveAttribute(
    'aria-valuenow',
    '200'
  );
});

test('a scope mode re-renders the preview when the cached meta has no scopes', async ({ page }) => {
  const requests: PreviewRequest[] = [];
  await installMocks(page, {
    previewMeta: { has_scopes: false },
    onPreview: (req) => requests.push(req)
  });
  await gotoAsset(page);
  await expect(page.getByText('No data')).toBeVisible();

  await pickScope(page, 'Parade');

  await expect.poll(() => requests.some((req) => req.scopes === true)).toBe(true);
});

test('lens profile failure can be retried', async ({ page }) => {
  let attempts = 0;
  await installMocks(page);
  await page.route('**/api/assets/*/lens-profile', (route) => {
    attempts += 1;
    if (attempts === 1) {
      return route.fulfill({
        status: 503,
        contentType: 'application/json',
        body: JSON.stringify({ message: 'Lens profile unavailable' })
      });
    }
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ matched: false, lens: null, edits: null })
    });
  });
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Lens Corrections', exact: true }).click();
  await page.getByRole('button', { name: 'Try again' }).click();

  await expect(page.getByRole('button', { name: 'Auto · No matching profile' })).toBeVisible();
  expect(attempts).toBe(2);
});

test('pending saves guard browser unload', async ({ page }) => {
  let releaseSave = (): void => {};
  const savePending = new Promise<void>((resolve) => {
    releaseSave = resolve;
  });
  await installMocks(page);
  await page.route('**/api/assets/*/edits', async (route) => {
    if (route.request().method() === 'PUT') await savePending;
    await route.fallback();
  });
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Edit Exposure value' }).click();
  const value = page.getByRole('textbox', { name: 'Exposure value' });
  await value.fill('1');
  await value.press('Enter');
  await expect(page.getByText('Saving…')).toBeVisible();

  const unloadPrevented = (): Promise<boolean> =>
    page.evaluate(() => {
      const event = new Event('beforeunload', { cancelable: true });
      window.dispatchEvent(event);
      return event.defaultPrevented;
    });
  expect(await unloadPrevented()).toBe(true);

  releaseSave();
  await expect(page.getByText('Saved')).toBeVisible();
  expect(await unloadPrevented()).toBe(false);
});

test('only sliders that drive a preview hint the alt drag', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Detail', exact: true }).click();
  const tooltip = page.locator('[data-tooltip-content]');
  await restingBox(geometrySlider(page, 'Radius'));
  await geometrySlider(page, 'Radius').hover();
  await expect(tooltip).toHaveText(/^(⌥|Alt) \+ drag to preview$/);
  await geometrySlider(page, 'Radius').dispatchEvent('pointerdown');
  await expect(tooltip).toHaveCount(0);
  await exposureSlider(page).hover();
  await page.waitForTimeout(PAST_TOOLTIP_DELAY_MS);
  await expect(tooltip).toHaveCount(0);
});

test('the clipping overlay toggles from the editor menu at desktop width', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  const more = page.getByRole('button', { name: 'More editor actions' });
  const clip = page.getByRole('button', { name: 'Clipping overlay' });
  await more.click();
  await expect(clip).toHaveAttribute('aria-pressed', 'false');
  await clip.click();
  await more.click();
  await expect(clip).toHaveAttribute('aria-pressed', 'true');
});

test('the grey background preference survives a reload', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  const stage = page.locator('.editor-stage');
  const preview = page.getByTestId('preview-image');
  await expect(stage).toHaveCSS('background-color', 'rgb(0, 0, 0)');
  await expect(preview).toHaveCSS('box-shadow', /56px/);
  await page.getByRole('button', { name: 'More editor actions' }).click();
  await page.getByRole('button', { name: 'Grey background' }).click();
  await expect(stage).toHaveCSS('background-color', 'rgb(118, 118, 118)');
  await expect(preview).not.toHaveCSS('box-shadow', /56px/);
  await expect(preview).toHaveCSS('box-shadow', /0px 0px 0px 1px/);

  await page.reload();
  await expect(page.locator('.editor-stage')).toHaveCSS('background-color', 'rgb(118, 118, 118)');
  await page.getByRole('button', { name: 'More editor actions' }).click();
  await expect(page.getByRole('button', { name: 'Grey background' })).toHaveAttribute(
    'aria-pressed',
    'true'
  );
});

test('the auto adjust shortcut applies every suggested field', async ({ page }) => {
  const requests: PreviewRequest[] = [];
  await installMocks(page, { onPreview: (req) => requests.push(req) });
  let auto = 0;
  const basic = {
    exposure_ev: 0.75,
    contrast: 12,
    dehaze: 9,
    clarity: 7,
    vibrance: 18,
    saturation: 5,
    white_balance: { mode: 'absolute', kelvin: 5200, tint: 4 }
  };
  const tone = { highlights: -40, shadows: 25, whites: -10, blacks: -15 };
  await page.route('**/api/assets/*/edits/auto', async (route) => {
    auto += 1;
    const body = JSON.parse(route.request().postData() ?? '{}');
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ ...body, basic: { ...body.basic, ...basic }, tone })
    });
  });
  await gotoAsset(page);

  await page.keyboard.press('ControlOrMeta+u');
  await expect(exposureSlider(page)).toHaveValue('0.75');
  await expect.poll(() => requests.at(-1)?.edits).toMatchObject({ basic, tone });
  expect(auto).toBe(1);
});

test('soft proof follows the export colour space', async ({ page }) => {
  const previews: PreviewRequest[] = [];
  await installMocks(page, { onPreview: recordViewPreviews(previews) });
  await gotoAsset(page);
  await openExportTab(page);
  await page.getByRole('combobox', { name: 'Color space' }).click();
  await page.getByRole('option', { name: 'Adobe RGB' }).click();

  await page.getByRole('button', { name: 'More editor actions' }).click();
  const proof = page.getByRole('checkbox', { name: 'Soft proof' });
  const warn = page.getByRole('checkbox', { name: 'Show gamut warning' });
  await expect(page.getByText('Soft proof · Adobe RGB')).toBeVisible();
  await warn.check();
  await expect(proof).toBeChecked();
  await expect(page.locator('[data-proof-beyond-screen]')).toContainText(
    'Adobe RGB reaches beyond this screen (sRGB)'
  );
  await expect
    .poll(() => previews.at(-1))
    .toMatchObject({ output_color_space: 'srgb', proof_color_space: 'adobergb', gamut_warn: true });

  await proof.uncheck();
  await expect(warn).not.toBeChecked();
  await expect(page.locator('[data-proof-beyond-screen]')).toBeHidden();
  await expect
    .poll(() => previews.at(-1))
    .toMatchObject({ proof_color_space: null, gamut_warn: false });
});

test('color range eyedropper samples maskless preview', async ({ page }) => {
  const previews: PreviewRequest[] = [];
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    onPreview: (request) => previews.push(request),
    onSave: (body) => saves.push(body)
  });
  await gotoAsset(page);

  await page.getByRole('tab', { name: 'Masks' }).click();
  await page.getByRole('button', { name: 'New mask' }).click();
  await page.getByRole('button', { name: 'Color range', exact: true }).click();

  const maskPreview = page.getByRole('button', { name: 'Toggle mask preview', exact: true });
  await expect(maskPreview).toHaveAttribute('aria-pressed', 'true');
  await expect
    .poll(() =>
      previews.some(
        (request) =>
          request.lane === 'weight' &&
          typeof request.preview_mode === 'object' &&
          request.preview_mode !== null &&
          'mask_weight' in request.preview_mode
      )
    )
    .toBe(true);

  const picker = page.getByRole('button', { name: 'Sample color from the photo' });
  const resetMask = page.getByRole('button', { name: 'Reset mask adjustments' });
  for (const control of [picker, resetMask]) {
    const bounds = await control.boundingBox();
    if (!bounds) throw new Error('Mask control has no bounds');
    expect(bounds.width).toBeGreaterThanOrEqual(24);
    expect(bounds.height).toBeGreaterThanOrEqual(24);
  }
  await picker.click();
  await expect
    .poll(() =>
      previews.some((request) => {
        const edits = request.edits as { masks?: unknown[] };
        return Array.isArray(edits.masks) && edits.masks.length === 0;
      })
    )
    .toBe(true);

  await page.getByRole('button', { name: 'Sample mask color' }).click();
  await expect.poll(() => saves.length).toBeGreaterThan(1);
  const body = saves.at(-1) as {
    manifest?: {
      ops?: {
        masks?: {
          layers?: Array<{
            components?: Array<{ kind?: { kind?: string; sample_rgb?: number[] } }>;
          }>;
        };
      };
    };
  };
  const kind = body.manifest?.ops?.masks?.layers?.[0]?.components?.[0]?.kind;
  expect(kind?.kind).toBe('color_range');
  expect(kind?.sample_rgb).toHaveLength(3);
  expect(kind?.sample_rgb).not.toEqual([0.5, 0.5, 0.5]);
  await expect(maskPreview).toHaveAttribute('aria-pressed', 'true');
  await expect(picker).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('button', { name: 'Sample mask color' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('button', { name: 'Sample mask color' })).toHaveCount(0);
  await expect(picker).toHaveAttribute('aria-pressed', 'false');
});

test('a new range mask after a hidden overlay shows mask preview and a gradient keeps it hidden', async ({
  page
}) => {
  await installMocks(page);
  await gotoAsset(page);

  await page.getByRole('tab', { name: 'Masks' }).click();
  await page.getByRole('button', { name: 'New mask' }).click();
  await page.getByRole('button', { name: 'Radial gradient', exact: true }).click();
  const shown = page.locator('button[aria-label="Toggle mask preview"][aria-pressed="true"]');
  const toggles = page.getByRole('button', { name: 'Toggle mask preview', exact: true });
  await expect(shown).toHaveCount(1);

  for (const [index, [tool, pressed]] of (
    [
      ['Luminance range', true],
      ['Color range', true],
      ['Linear gradient', false]
    ] as const
  ).entries()) {
    await shown.click();
    await expect(shown).toHaveCount(0);

    await page.getByRole('button', { name: 'New mask' }).click();
    await page.getByRole('button', { name: tool, exact: true }).click();
    await expect(toggles).toHaveCount(index + 2);
    await expect(shown).toHaveCount(pressed ? 1 : 0);
  }
});

test('the mask weight hides for a held original without a new render', async ({ page }) => {
  const previews: PreviewRequest[] = [];
  await installMocks(page, { onPreview: recordViewPreviews(previews) });
  await gotoAsset(page);

  await page.getByRole('tab', { name: 'Masks' }).click();
  await page.getByRole('button', { name: 'New mask' }).click();
  await page.getByRole('button', { name: 'Color range', exact: true }).click();
  const weight = page.getByTestId('mask-weight');
  await expect(weight).toBeVisible();
  const weights = (): number => previews.filter((request) => request.lane === 'weight').length;
  const rendered = weights();

  const toggled = previews.length;
  await page.getByRole('button', { name: 'More editor actions' }).click();
  await page.getByRole('button', { name: 'Clipping overlay' }).click();
  await expect.poll(() => previews.length).toBeGreaterThan(toggled);
  expect(previews.at(-1)?.preview_mode).toBe('none');

  await page.locator('.editor-stage').hover();
  await page.keyboard.down('\\');
  await expect(weight).toHaveCount(0);
  await page.keyboard.up('\\');
  await expect(weight).toBeVisible();
  await page.keyboard.down('<');
  await expect(weight).toHaveCount(0);
  await page.keyboard.up('<');
  await expect(weight).toBeVisible();
  expect(weights()).toBe(rendered);
});

test('color range eyedropper keeps the maskless preview through a clipping toggle', async ({
  page
}) => {
  const previews: PreviewRequest[] = [];
  await installMocks(page, { onPreview: recordViewPreviews(previews) });
  await gotoAsset(page);

  await page.getByRole('tab', { name: 'Masks' }).click();
  await page.getByRole('button', { name: 'New mask' }).click();
  await page.getByRole('button', { name: 'Color range', exact: true }).click();
  await page.getByRole('button', { name: 'Sample color from the photo' }).click();
  const maskCount = (request: PreviewRequest | undefined): number =>
    ((request?.edits as { masks?: unknown[] } | undefined)?.masks ?? []).length;
  await expect.poll(() => previews.length > 0 && maskCount(previews.at(-1)) === 0).toBe(true);

  const toggled = previews.length;
  await page.getByRole('button', { name: 'More editor actions' }).click();
  await page.getByRole('button', { name: 'Clipping overlay' }).click();
  await expect.poll(() => previews.length).toBeGreaterThan(toggled);
  expect(previews.slice(toggled).map(maskCount)).toEqual(previews.slice(toggled).map(() => 0));
});

test('white balance eyedropper applies the sampled neutral to both sliders', async ({ page }) => {
  const saves: Array<Record<string, unknown>> = [];
  const sampled: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    onSave: (body) => saves.push(body),
    onWhiteBalance: (route) => {
      sampled.push((route.request().postDataJSON() as Record<string, unknown>) ?? {});
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ mode: 'absolute', kelvin: 4100, tint: 6 })
      });
    }
  });
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Pick white balance' }).click();
  const surface = page.getByTestId('wb-picker-surface');
  await expect(surface).toBeVisible();
  const box = await surface.boundingBox();
  if (!box) throw new Error('white balance picker has no box');
  const readout = page.getByTestId('wb-picker-readout');
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await expect(readout).toContainText('4100 K');
  await page.mouse.move(1, 1);
  await expect(readout).toHaveCount(0);
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.up();

  await expect(surface).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Edit Temperature value' })).toHaveText('4100 K');
  await expect(page.getByRole('button', { name: 'Edit Tint value' })).toHaveText('6');
  const picked = sampled.at(-1);
  expect(picked?.u).toBeCloseTo(0.5, 1);
  expect(picked?.w).toBe(0);
  await expect.poll(() => saves.length).toBeGreaterThan(0);
});

test('dragging a white balance box samples its area', async ({ page }) => {
  const sampled: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    onWhiteBalance: (route) => {
      sampled.push((route.request().postDataJSON() as Record<string, unknown>) ?? {});
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ mode: 'absolute', kelvin: 3900, tint: 3 })
      });
    }
  });
  await gotoAsset(page);

  await page.keyboard.press('Shift+M');
  await page.keyboard.press('w');
  await expect(page.getByRole('button', { name: 'Pick white balance' })).toHaveAttribute(
    'aria-pressed',
    'true'
  );
  const surface = page.getByTestId('wb-picker-surface');
  const box = await surface.boundingBox();
  if (!box) throw new Error('white balance picker has no box');
  await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.3);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.6, box.y + box.height * 0.7, { steps: 5 });

  await expect(page.getByTestId('wb-picker-box')).toBeVisible();
  await expect(page.getByTestId('wb-picker-readout')).toContainText('3900 K');
  await page.mouse.up();

  await expect(surface).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Edit Temperature value' })).toHaveText('3900 K');
  const picked = sampled.at(-1);
  expect(picked?.u).toBeCloseTo(0.2, 1);
  expect(picked?.v).toBeCloseTo(0.3, 1);
  expect(picked?.w).toBeCloseTo(0.4, 1);
  expect(picked?.h).toBeCloseTo(0.4, 1);
});

test('a rejected white balance sample toasts and keeps the picker open', async ({ page }) => {
  let reject = true;
  await installMocks(page, {
    onWhiteBalance: (route) => {
      if (reject) {
        return route.fulfill({
          status: 422,
          contentType: 'application/json',
          body: JSON.stringify({
            code: 'invalid',
            message: 'No usable colour here'
          })
        });
      }
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ mode: 'absolute', kelvin: 4700, tint: 2 })
      });
    }
  });
  await gotoAsset(page);

  const button = page.getByRole('button', { name: 'Pick white balance' });
  await button.click();
  const surface = page.getByTestId('wb-picker-surface');
  await surface.click();

  await expect(page.getByRole('status').filter({ hasText: 'No usable colour here' })).toBeVisible();
  await expect(page.getByTestId('wb-picker-readout')).toContainText('No usable colour here');
  await expect(surface).toBeVisible();
  await expect(button).toHaveAttribute('aria-pressed', 'true');

  reject = false;
  await surface.click();

  await expect(surface).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Edit Temperature value' })).toHaveText('4700 K');
});

test('auto white balance solves without touching exposure', async ({ page }) => {
  await installMocks(page, {
    onWhiteBalance: (route) =>
      route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ mode: 'absolute', kelvin: 6100, tint: -4 })
      })
  });
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Auto white balance' }).click();

  await expect(page.getByRole('button', { name: 'Edit Temperature value' })).toHaveText('6100 K');
  await expect(page.getByRole('button', { name: 'Edit Tint value' })).toHaveText('-4');
  await expect(page.getByRole('button', { name: 'Edit Exposure value' })).toHaveText('0.00');
});

test('raw white balance edits kelvin from the as-shot white', async ({ page }) => {
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, { onSave: (body) => saves.push(body) });
  await gotoAsset(page);

  const temperature = page.getByRole('button', { name: 'Edit Temperature value' });
  const slider = page.getByRole('slider', { name: 'Temperature', exact: true });
  await expect(temperature).toHaveText('5200 K');
  await expect(page.getByRole('button', { name: 'Edit Tint value' })).toHaveText('8');
  await expect(slider).toHaveAttribute('aria-valuetext', '5200 K');

  await temperature.click();
  await page.getByRole('textbox', { name: 'Temperature value' }).fill('3200');
  await page.keyboard.press('Enter');

  await expect(temperature).toHaveText('3200 K');
  await expect
    .poll(() => (saves.at(-1)?.manifest as { ops?: Record<string, unknown> })?.ops?.white_balance)
    .toEqual({ mode: 'absolute', kelvin: 3200, tint: 8 });

  await slider.dblclick();

  await expect(temperature).toHaveText('5200 K');
  await expect
    .poll(() => (saves.at(-1)?.manifest as { ops?: Record<string, unknown> })?.ops)
    .not.toHaveProperty('white_balance');
});

test('non-raw white balance stays relative', async ({ page }) => {
  await installMocks(page, { asShot: { raw: false, kelvin: 6504, tint: 10 } });
  await gotoAsset(page);

  await expect(page.getByRole('button', { name: 'Edit Temperature value' })).toHaveText('0');
  await expect(page.getByRole('slider', { name: 'Tint', exact: true })).toHaveAttribute(
    'max',
    '100'
  );
});

test('mask rename commits when its field loses focus', async ({ page }) => {
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, { onSave: (body) => saves.push(body) });
  await gotoAsset(page);

  await page.getByRole('tab', { name: 'Masks' }).click();
  await page.getByRole('button', { name: 'New mask' }).click();
  await page.getByRole('button', { name: 'Linear gradient', exact: true }).click();
  await page.getByRole('button', { name: 'Mask 1', exact: true }).dblclick();
  const name = page.getByRole('textbox', { name: 'Mask name' });
  await expect(name).toBeFocused();
  await name.fill('Sky');
  await name.evaluate((input) => input.blur());

  await expect(page.getByRole('button', { name: 'Sky', exact: true })).toBeVisible();
  await expect
    .poll(() => {
      const body = saves.at(-1) as {
        manifest?: { ops?: { masks?: { layers?: Array<{ name?: string }> } } };
      };
      return body.manifest?.ops?.masks?.layers?.[0]?.name;
    })
    .toBe('Sky');
});

test('dragging the radial centre handle moves the saved shape', async ({ page }) => {
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, { onSave: (body) => saves.push(body) });
  await gotoAsset(page);

  await page.getByRole('tab', { name: 'Masks' }).click();
  await page.getByRole('button', { name: 'New mask' }).click();
  await page.getByRole('button', { name: 'Radial gradient', exact: true }).click();

  const centre = page.getByRole('button', { name: 'Radial center' });
  await expect(centre).toBeVisible();
  const box = await centre.boundingBox();
  if (!box) throw new Error('radial centre handle has no box');
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 60, box.y + box.height / 2, { steps: 4 });
  await page.mouse.up();

  await expect
    .poll(() => {
      const body = saves.at(-1) as {
        manifest?: {
          ops?: {
            masks?: {
              layers?: Array<{
                components?: Array<{ kind?: { kind?: string; center?: { x: number } } }>;
              }>;
            };
          };
        };
      };
      return body?.manifest?.ops?.masks?.layers?.[0]?.components?.[0]?.kind?.center?.x ?? 0.5;
    })
    .toBeGreaterThan(0.5);
});

test('the radial rotation grip saves the angle', async ({ page }) => {
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, { onSave: (body) => saves.push(body), previewBody: makePng(60, 40) });
  await gotoAsset(page);

  await page.getByRole('tab', { name: 'Masks' }).click();
  await page.getByRole('button', { name: 'New mask' }).click();
  await page.getByRole('button', { name: 'Radial gradient', exact: true }).click();

  const centre = await page.getByRole('button', { name: 'Radial center' }).boundingBox();
  const grip = await page.getByRole('button', { name: 'Radial rotation' }).boundingBox();
  if (!centre || !grip) throw new Error('radial handles have no box');
  const cx = centre.x + centre.width / 2;
  const cy = centre.y + centre.height / 2;
  await page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2);
  await page.mouse.down();
  await page.mouse.move(cx, cy + 80, { steps: 6 });
  await page.mouse.up();

  await expect
    .poll(() => {
      const body = saves.at(-1) as {
        manifest?: {
          ops?: {
            masks?: { layers?: Array<{ components?: Array<{ kind?: { angle?: number } }> }> };
          };
        };
      };
      return body?.manifest?.ops?.masks?.layers?.[0]?.components?.[0]?.kind?.angle ?? 0;
    })
    .toBeCloseTo(90, 0);
});

test('keyboard help toggles with ? and opens from the editor menu, filtering and splitting binds by context', async ({
  page
}) => {
  await installMocks(page);
  await gotoAsset(page);
  const help = page.getByRole('heading', { name: 'Keyboard shortcuts' });

  await page.keyboard.press('Shift+/');
  await expect(help).toBeVisible();
  await expect(page.getByText('Open Crop', { exact: true })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Available in the editor' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Elsewhere in the app' })).toBeVisible();
  await expect(page.getByText('Undo', { exact: true })).toBeVisible();
  await expect(page.locator('kbd', { hasText: 'Ctrl+Z' }).first()).toBeVisible();

  await page.getByLabel('Filter shortcuts').fill('retouch');
  await expect(page.getByText('Open Retouch', { exact: true })).toBeVisible();
  await expect(page.getByText('Undo', { exact: true })).toHaveCount(0);

  await page.keyboard.press('Escape');
  await expect(help).toHaveCount(0);

  await page.getByRole('button', { name: 'More editor actions' }).click();
  await page.getByRole('button', { name: 'Keyboard shortcuts' }).click();
  await expect(help).toBeVisible();
  await expect(page.getByText('Open Crop', { exact: true })).toBeVisible();

  await page.keyboard.press('Escape');
  await expect(help).toHaveCount(0);
  await page.keyboard.press('Shift+M');
  await page.keyboard.press('Shift+/');
  await expect(page.getByRole('heading', { name: 'Available in the Masks panel' })).toBeVisible();
  for (const label of [
    'Keep a radial round while resizing it',
    'Snap a linear gradient to 45° steps',
    'Move a polygon corner straight across or straight up and down'
  ]) {
    await expect(page.getByText(label, { exact: true })).toBeVisible();
  }
});

test('Shift+D opens Develop, Shift+Q Retouch and Shift+M Masks', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  await page.keyboard.press('Shift+Q');
  await expect(page.getByRole('tab', { name: 'Retouch' })).toHaveAttribute('aria-selected', 'true');

  await page.keyboard.press('Shift+M');
  await expect(page.getByRole('tab', { name: 'Masks' })).toHaveAttribute('aria-selected', 'true');

  await page.keyboard.press('Shift+D');
  await expect(page.getByRole('tab', { name: 'Develop' })).toHaveAttribute('aria-selected', 'true');
});

test('editor tool tabs switch panels with pointer clicks', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  for (const name of ['Masks', 'Retouch', 'Crop', 'Export', 'Develop']) {
    const tab = page.getByRole('tab', { name });
    await tab.click();
    await expect(tab).toHaveAttribute('aria-selected', 'true');
    await expect(page.getByRole('tabpanel', { name })).toBeVisible();
  }
});

test('the Export tab sits in line under the other tool tabs', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  const tops = [];
  for (const name of ['Retouch', 'Crop', 'Export']) {
    const box = await page.getByRole('tab', { name }).boundingBox();
    if (!box) throw new Error(`${name} tab has no box`);
    tops.push(box.y);
  }
  const [retouch = 0, crop = 0, exportTop = 0] = tops;
  expect(exportTop - crop).toBeCloseTo(crop - retouch, 0);
});

test('tab hides the side panels and shift+tab hides all chrome', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  const controls = page.getByRole('complementary', { name: 'Editor controls' });
  await expect(controls).toBeVisible();

  await page.keyboard.press('Tab');
  await expect(controls).toBeHidden();

  await page.keyboard.press('Tab');
  await expect(controls).toBeVisible();

  await page.keyboard.press('Shift+Tab');
  await expect(controls).toBeHidden();
});

test('fullscreen leaves only the image and exit control', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  await page.getByRole('button', { name: 'More editor actions' }).click();
  await page.getByRole('button', { name: 'Fullscreen', exact: true }).click();

  await expect(page.getByRole('application')).toBeVisible();
  await expect(page.getByRole('navigation', { name: 'Editor toolbar' })).toHaveCount(0);
  await expect(
    page.getByRole('navigation', { name: 'Editor status and view controls' })
  ).toHaveCount(0);
  await expect(page.getByRole('complementary', { name: 'Editor controls' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^Exit fullscreen/ })).toBeVisible();

  await page.keyboard.press('Escape');
  await expect(page.getByRole('navigation', { name: 'Editor toolbar' })).toBeVisible();
});

test('the editor menu opens photo info, which I closes', async ({ page }) => {
  await installMocks(page, {
    assets: [{ ...ASSET_SUMMARY, exifInfo: { make: 'SONY', model: 'ILCE-7M3' } }]
  });
  await gotoAsset(page);

  await page.getByRole('button', { name: 'More editor actions' }).click();
  await page.getByRole('button', { name: 'Info', exact: true }).click();
  const camera = page.getByText(/ILCE-7M3/);
  await expect(camera).toBeVisible();

  await page.keyboard.press('i');
  await expect(camera).toBeHidden();
});

test('collapsed editor controls leave the canvas and retain their state', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  await expect(page.getByRole('navigation', { name: 'Global navigation' })).toHaveCount(0);
  await expect(page.getByRole('complementary', { name: 'Library' })).toHaveCount(0);
  await page.getByRole('tab', { name: 'Masks' }).click();
  const controls = page.locator('aside[aria-label="Editor controls"]');
  const viewer = page.getByRole('application');
  const openWidth = await controls.evaluate((element) => element.getBoundingClientRect().width);
  const viewerWidth = await viewer.evaluate((element) => element.getBoundingClientRect().width);
  expect(openWidth).toBe(384);

  await page.getByRole('tab', { name: 'Masks' }).click();
  await expect(controls).toBeHidden();
  expect(await controls.evaluate((element) => element.getBoundingClientRect().width)).toBe(0);
  expect(await viewer.evaluate((element) => element.getBoundingClientRect().width)).toBe(
    viewerWidth + openWidth
  );

  await page.getByRole('tab', { name: 'Masks' }).click();
  await expect(page.getByRole('tab', { name: 'Masks' })).toHaveAttribute('aria-selected', 'true');
  await expect
    .poll(() => controls.evaluate((element) => element.getBoundingClientRect().width))
    .toBe(384);
});

test('Crop pane always exposes crop controls', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  await page.getByRole('tab', { name: 'Crop' }).click();
  await expect(page.getByRole('tab', { name: 'Crop' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByRole('button', { name: 'Angle', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'resize nw' })).toBeVisible();

  const saved = page.waitForRequest(
    (request) => request.url().endsWith('/edits') && request.method() === 'PUT'
  );
  await geometrySlider(page, 'Angle').fill('5');
  const request = await saved;
  const body = request.postDataJSON() as {
    manifest: { ops: { transform?: { angle?: number } } };
    action: string | null;
  };
  expect(body.manifest.ops.transform?.angle).toBe(5);
  expect(body.action).toBe('Straighten');
  await page.getByRole('tab', { name: 'Develop' }).click();
  await expect(page.getByRole('button', { name: 'resize nw' })).toHaveCount(0);
});

test('perspective sliders save into the transform op', async ({ page }) => {
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, { onSave: (body) => saves.push(body) });
  await gotoAsset(page);

  await page.getByRole('tab', { name: 'Crop' }).click();
  await expect(page.getByRole('button', { name: 'resize nw' })).toBeVisible();
  await geometrySlider(page, 'Vertical').fill('40');
  await geometrySlider(page, 'Aspect').fill('-25');

  await expect
    .poll(() => {
      const body = saves.at(-1) as
        | {
            manifest: {
              ops: { transform?: { perspective?: { vertical?: number; aspect?: number } } };
            };
          }
        | undefined;
      return body?.manifest.ops.transform?.perspective;
    })
    .toMatchObject({ vertical: 40, aspect: -25 });
});

test('perspective corner handles drag into the transform op', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  await page.getByRole('tab', { name: 'Crop' }).click();
  await expect(page.getByRole('button', { name: 'perspective corner 1' })).toHaveCount(0);

  await page.getByRole('button', { name: 'Corner handles' }).click();
  const handle = page.getByRole('button', { name: 'perspective corner 1' });
  await expect(handle).toBeVisible();

  const box = await handle.boundingBox();
  if (!box) throw new Error('corner handle has no box');
  const saved = page.waitForRequest(
    (request) => request.url().endsWith('/edits') && request.method() === 'PUT'
  );
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 30, box.y + box.height / 2 + 20, { steps: 5 });
  await page.mouse.up();

  const request = await saved;
  const body = request.postDataJSON() as {
    manifest: { ops: { transform?: { perspective?: { corners?: number[][] } } } };
    action: string | null;
  };
  const corners = body.manifest.ops.transform?.perspective?.corners;
  expect(body.action).toBe('Perspective');
  expect(corners).toBeDefined();
  expect(corners?.[0]?.[0]).toBeGreaterThan(0);
  expect(corners?.[0]?.[1]).toBeGreaterThan(0);
});

async function dragCropCorner(page: import('@playwright/test').Page): Promise<void> {
  const handle = page.getByRole('button', { name: 'resize nw' });
  const box = await handle.boundingBox();
  if (!box) throw new Error('crop handle has no box');
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 40, box.y + box.height / 2 + 30, { steps: 5 });
  await page.mouse.up();
}

test('o cycles the crop guide and the choice survives a reload', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);
  await page.keyboard.press('Shift+R');
  const guide = page.getByTestId('crop-guide');
  await expect(guide).toHaveAttribute('data-mode', 'thirds');
  for (const [mode, turn] of [
    ['golden', null],
    ['spiral', '0'],
    ['spiral', '1'],
    ['diagonal', null],
    ['triangle', '0'],
    ['triangle', '1'],
    ['grid', null],
    ['off', null]
  ] as const) {
    await page.keyboard.press('o');
    await expect(guide).toHaveAttribute('data-mode', mode);
    if (turn === null) await expect(guide).not.toHaveAttribute('data-turn');
    else await expect(guide).toHaveAttribute('data-turn', turn);
  }
  await page.keyboard.press('o');
  await page.keyboard.press('o');
  await page.keyboard.press('o');
  await expect(guide).toHaveAttribute('data-mode', 'spiral');
  await expect(guide).toHaveAttribute('data-turn', '0');
  await page.keyboard.press('Shift+O');
  await expect(guide).toHaveAttribute('data-turn', '1');
  await page.getByRole('button', { name: 'Turn guide' }).click();
  await expect(guide).toHaveAttribute('data-turn', '2');

  await gotoAsset(page);
  await page.keyboard.press('Shift+R');
  await expect(page.getByTestId('crop-guide')).toHaveAttribute('data-mode', 'spiral');
  await expect(page.getByTestId('crop-guide')).toHaveAttribute('data-turn', '2');
  await expect(page.getByRole('button', { name: 'Crop guide: Golden spiral' })).toBeVisible();
});

async function cropRatio(page: import('@playwright/test').Page): Promise<number> {
  const text = (await page.getByTestId('crop-output-size').textContent()) ?? '';
  const [w, h] = text.replace(' px', '').split(' × ').map(Number);
  return (w ?? 0) / (h ?? 1);
}

test('ratio chips, the orientation button and a typed ratio drive the output size', async ({
  page
}) => {
  await page.addInitScript(() =>
    localStorage.setItem('immich-edit:editorUi', JSON.stringify({ inspectorWidth: 320 }))
  );
  const patches: Record<string, unknown>[] = [];
  await installMocks(page, {
    previewBody: makePng(60, 40),
    onPreferences: (patch) => patches.push(patch)
  });
  await gotoAsset(page);
  await page.keyboard.press('Shift+R');
  await expect(page.getByTestId('crop-output-size')).toHaveText('6000 × 4000 px');
  const chips = page.getByRole('radiogroup', { name: 'Aspect ratio' });
  const field = page.getByRole('textbox', { name: 'Ratio' });

  await page.getByRole('button', { name: 'More ratios' }).click();
  await page.getByRole('button', { name: '5:4', exact: true }).click();
  await expect.poll(() => cropRatio(page)).toBeCloseTo(5 / 4, 2);
  await expect(page.getByRole('button', { name: 'More ratios' })).toHaveAttribute(
    'aria-pressed',
    'true'
  );

  await page.getByRole('button', { name: 'Switch to portrait' }).click();
  await expect.poll(() => cropRatio(page)).toBeCloseTo(4 / 5, 2);
  await expect(field).toHaveValue('4:5');
  await page.mouse.move(0, 0);

  await chips.getByRole('radio', { name: '9:16', exact: true }).click();
  await expect.poll(() => cropRatio(page)).toBeCloseTo(9 / 16, 2);

  await field.fill('2.39');
  await expect(page.getByText('= 2.39 : 1')).toBeVisible();
  await field.press('Enter');
  await expect.poll(() => cropRatio(page)).toBeCloseTo(2.39, 2);
  await expect(field).toHaveValue('2.39:1');

  await page.getByRole('button', { name: 'Save ratio' }).click();
  expect(patches.at(-1)).toEqual({ crop_ratios: [{ num: 239, den: 100 }] });
  const more = page.getByRole('button', { name: 'More ratios' });
  await expect(more).toHaveAttribute('aria-pressed', 'true');
  await expect(chips.getByRole('radio')).toHaveCount(6);

  await field.fill('7:3');
  await field.blur();
  await expect.poll(() => cropRatio(page)).toBeCloseTo(7 / 3, 2);
  await more.click();
  await page.getByRole('button', { name: '2.39:1', exact: true }).click();
  await expect.poll(() => cropRatio(page)).toBeCloseTo(2.39, 2);
  await page.getByRole('button', { name: 'Remove ratio' }).click();
  await more.click();
  await expect(page.getByRole('button', { name: '2.39:1', exact: true })).toHaveCount(0);
  await page.keyboard.press('Escape');
  expect(patches.at(-1)).toEqual({ crop_ratios: [] });
});

test('a wide inspector shows every ratio as a chip and both crop rows fill its width', async ({
  page
}) => {
  const rows = async (
    inspectorWidth: number
  ): Promise<{ field: number; chips: number; row: number }> => {
    await page.evaluate(
      (width) =>
        localStorage.setItem('immich-edit:editorUi', JSON.stringify({ inspectorWidth: width })),
      inspectorWidth
    );
    await gotoAsset(page);
    await page.keyboard.press('Shift+R');
    return {
      field: (await page.getByRole('textbox', { name: 'Ratio' }).boundingBox())?.width ?? 0,
      chips: right(await page.getByRole('radiogroup', { name: 'Aspect ratio' }).boundingBox()),
      row: right(await page.getByRole('button', { name: 'Save ratio' }).boundingBox())
    };
  };
  await installMocks(page, { previewBody: makePng(60, 40) });
  await gotoAsset(page);

  const narrow = await rows(320);
  const chips = page.getByRole('radiogroup', { name: 'Aspect ratio' });
  await expect(page.getByRole('button', { name: 'More ratios' })).toBeVisible();
  await expect(chips.getByRole('radio', { name: '7:5', exact: true })).toHaveCount(0);
  const lastChip = right(await page.getByRole('button', { name: 'More ratios' }).boundingBox());
  expect(Math.abs(lastChip - narrow.row)).toBeLessThan(1);

  const wide = await rows(520);
  await expect(chips.getByRole('radio', { name: '5:4', exact: true })).toBeVisible();
  await expect(chips.getByRole('radio', { name: '7:5', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'More ratios' })).toHaveCount(0);
  expect(wide.field).toBeGreaterThan(narrow.field + 150);
  const lastRatio = right(
    await chips.getByRole('radio', { name: '7:5', exact: true }).boundingBox()
  );
  expect(Math.abs(lastRatio - wide.row)).toBeLessThan(1);
  expect(Math.abs(wide.chips - wide.row)).toBeLessThan(1);

  await chips.getByRole('radio', { name: '7:5', exact: true }).click();
  await expect.poll(() => cropRatio(page)).toBeCloseTo(7 / 5, 2);
});

function right(box: { x: number; width: number } | null): number {
  return box ? box.x + box.width : 0;
}

test('the ratio chips and the ratio row fit the narrowest inspector', async ({ page }) => {
  await page.addInitScript(() =>
    localStorage.setItem('immich-edit:editorUi', JSON.stringify({ inspectorWidth: 320 }))
  );
  await installMocks(page, { previewBody: makePng(60, 40) });
  await gotoAsset(page);
  await page.keyboard.press('Shift+R');
  const chips = page.getByRole('radiogroup', { name: 'Aspect ratio' });
  const first = await chips.getByRole('radio', { name: 'Original' }).boundingBox();
  const more = await page.getByRole('button', { name: 'More ratios' }).boundingBox();
  expect(more?.y).toBe(first?.y);
  const field = await page.getByRole('textbox', { name: 'Ratio' }).boundingBox();
  const flip = await page.getByRole('button', { name: 'Switch to portrait' }).boundingBox();
  expect(flip?.width).toBe(28);
  expect(flip?.height).toBe(28);
  expect(flip?.height).toBeCloseTo(field?.height ?? 0, 0);
});

test('a line drawn with the straighten tool, shift or right button levels the photo', async ({
  page
}) => {
  await installMocks(page);
  await gotoAsset(page);
  await page.keyboard.press('Shift+R');
  await expect(page.getByRole('button', { name: 'resize nw' })).toBeVisible();

  const straighten = page.getByRole('button', { name: 'Straighten', exact: true });
  const angle = async () => Number(await geometrySlider(page, 'Angle').inputValue());
  for (const how of ['tool', 'shift', 'right'] as const) {
    const before = await angle();
    if (how === 'tool') {
      await page.keyboard.press('a');
      await expect(straighten).toHaveAttribute('aria-pressed', 'true');
    }
    const surface =
      how === 'tool' ? page.getByTestId('straighten-surface') : page.locator('.cursor-move');
    const box = await restingBox(surface);
    const x = box.x + box.width * 0.25;
    const y = box.y + box.height * 0.5;
    if (how === 'shift') await page.keyboard.down('Shift');
    const button = how === 'right' ? 'right' : 'left';
    await page.mouse.move(x, y);
    await page.mouse.down({ button });
    await page.mouse.move(x + 200, y + 200 * Math.tan((10 * Math.PI) / 180), { steps: 6 });
    await page.mouse.up({ button });
    if (how === 'shift') await page.keyboard.up('Shift');

    await expect.poll(async () => (await angle()) - before).toBeCloseTo(-10, 0);
    await expect(straighten).toHaveAttribute('aria-pressed', 'false');
  }
});

test('dragging a crop corner shows its size and ratio on the photo', async ({ page }) => {
  await installMocks(page, { previewBody: makePng(60, 40) });
  await gotoAsset(page);
  await page.keyboard.press('Shift+R');
  const corner = page.getByRole('button', { name: 'resize se' });
  const box = await corner.boundingBox();
  if (!box) throw new Error('crop handle has no box');
  const readout = page.locator('[data-photo-pill]');
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x - 60, box.y - 20, { steps: 4 });
  await expect(readout).toHaveText(/^\d+ × \d+ · [\d.]+ : 1$/);
  await expect(corner).toHaveAttribute('data-active', '');
  await page.mouse.up();
  await expect(readout).toHaveCount(0);
  await expect(corner).not.toHaveAttribute('data-active');
});

test('a crop saves on release, undo restores it and Escape stays on Crop', async ({ page }) => {
  await installMocks(page, { previewBody: makePng(60, 40) });
  await gotoAsset(page);

  await page.keyboard.press('Shift+R');
  const geometryTab = page.getByRole('tab', { name: 'Crop' });
  await expect(geometryTab).toHaveAttribute('aria-selected', 'true');
  const output = page.getByTestId('crop-output-size');
  await expect(output).toHaveText('6000 × 4000 px');

  const saved = page.waitForRequest(
    (request) => request.url().endsWith('/edits') && request.method() === 'PUT'
  );
  await dragCropCorner(page);
  const body = (await saved).postDataJSON() as {
    manifest: { ops: { transform?: { crop?: { w: number } } } };
    action: string | null;
  };
  expect(body.manifest.ops.transform?.crop?.w).toBeLessThan(1);
  expect(body.action).toBe('Crop');
  await expect(output).not.toHaveText('6000 × 4000 px');

  await page.keyboard.press('ControlOrMeta+z');
  await expect(output).toHaveText('6000 × 4000 px');

  await page.keyboard.press('Escape');
  await expect(geometryTab).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByRole('button', { name: 'resize nw' })).toBeVisible();
});

test('the active Crop tab collapses the panels like any other tab', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);
  const geometryTab = page.getByRole('tab', { name: 'Crop' });
  await geometryTab.click();
  await expect(page.getByRole('button', { name: 'resize nw' })).toBeVisible();

  await geometryTab.click();
  await expect(page.getByRole('complementary', { name: 'Editor controls' })).toBeHidden();
  await expect(geometryTab).toHaveAttribute('aria-selected', 'false');

  await page.keyboard.press('Shift+D');
  await expect(page.getByRole('tab', { name: 'Develop' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByRole('button', { name: 'resize nw' })).toHaveCount(0);
});

test('Enter does not leave Crop after a mouse click on a panel button', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);
  await page.keyboard.press('Shift+R');
  await expect(page.getByRole('button', { name: 'resize nw' })).toBeVisible();

  const guide = page.getByRole('button', { name: /^Crop guide: / });
  const before = await guide.getAttribute('aria-label');
  await guide.click();
  const after = await guide.getAttribute('aria-label');
  expect(after).not.toBe(before);

  await page.keyboard.press('Enter');
  await expect(page.getByRole('tab', { name: 'Crop' })).toHaveAttribute('aria-selected', 'true');
});

test('Enter still activates a button reached with Tab', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);
  await page.keyboard.press('Shift+R');
  const guide = page.getByRole('button', { name: /^Crop guide: / });
  await expect(guide).toBeVisible();
  const before = await guide.getAttribute('aria-label');
  await guide.focus();
  await expect(guide).toBeFocused();

  await page.keyboard.press('Enter');
  await expect(guide).not.toHaveAttribute('aria-label', before ?? '');
  await expect(page.getByRole('tab', { name: 'Crop' })).toHaveAttribute('aria-selected', 'true');
});

test('lens reset clears all profile edits', async ({ page }) => {
  await installMocks(page, {
    editRecord: {
      ...NEUTRAL_RECORD,
      hash: 'hash-lens',
      manifest: {
        schema_version: 3,
        ops: {
          lens_profile: {
            profile_enabled: true,
            ca_enabled: true,
            constrain_crop: true,
            distortion_amount: 70,
            vignette_amount: 80,
            k1: 0.1,
            k2: 0.2,
            k3: 0.3,
            vk1: 0.4,
            vk2: 0.5,
            vk3: 0.6,
            ca_red: 12,
            ca_blue: -8
          }
        }
      }
    }
  });
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Lens Corrections', exact: true }).click();
  const reset = page.getByRole('button', { name: 'Reset Lens Corrections', exact: true });
  const resetBounds = await reset.boundingBox();
  if (!resetBounds) throw new Error('Lens reset has no bounds');
  expect(resetBounds.width).toBeGreaterThanOrEqual(24);
  expect(resetBounds.height).toBeGreaterThanOrEqual(24);
  await expect(page.getByLabel('Enable Profile Corrections')).toBeChecked();
  await expect(page.getByLabel('Remove Chromatic Aberration')).toBeChecked();

  const deleted = page.waitForRequest(
    (request) => request.url().endsWith('/edits') && request.method() === 'DELETE'
  );
  await reset.click();
  await deleted;

  await expect(page.getByLabel('Enable Profile Corrections')).not.toBeChecked();
  await expect(page.getByLabel('Remove Chromatic Aberration')).not.toBeChecked();
  await expect(page.getByLabel('Constrain Crop')).not.toBeChecked();
  await expect(
    page
      .locator('div.group', { has: page.getByRole('button', { name: 'Distortion' }) })
      .getByRole('slider')
  ).toHaveValue('100');
  await expect(
    page
      .locator('div.group', { has: page.getByRole('button', { name: 'Vignetting' }) })
      .getByRole('slider')
  ).toHaveValue('100');
});

async function mockSonyProfile(page: Page, auto: boolean): Promise<void> {
  await page.route('**/api/assets/*/lens-profile', (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        matched: true,
        lens: 'Sony FE 35mm f/1.8',
        focal_length: 35,
        aperture: 1.8,
        auto,
        edits: {
          k1: -0.1,
          k2: 0,
          k3: 0,
          vk1: -0.3,
          vk2: 0,
          vk3: 0,
          ca_red_scale_x10000: 0,
          ca_blue_scale_x10000: 0
        }
      })
    })
  );
}

test('a matched profile corrects a raw file until the user says otherwise', async ({ page }) => {
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    previewMeta: { is_raw: true },
    editRecord: { ...NEUTRAL_RECORD, manifest: { schema_version: 4, ops: {} } },
    onSave: (body) => saves.push(body)
  });
  await mockSonyProfile(page, true);
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Lens Corrections', exact: true }).click();
  const toggle = page.getByLabel('Enable Profile Corrections');
  await expect(toggle).toBeChecked();
  await expect(page.getByText('Enable Profile Corrections · Auto')).toBeVisible();

  await toggle.uncheck();
  await expect
    .poll(() => saves.some((s) => JSON.stringify(s).includes('"profile_enabled":false')))
    .toBe(true);
});

test('an instance opt-out leaves a matched profile off until enabled', async ({ page }) => {
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    previewMeta: { is_raw: true },
    editRecord: { ...NEUTRAL_RECORD, manifest: { schema_version: 4, ops: {} } },
    onSave: (body) => saves.push(body)
  });
  await mockSonyProfile(page, false);
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Lens Corrections', exact: true }).click();
  const toggle = page.getByLabel('Enable Profile Corrections');
  await expect(toggle).not.toBeChecked();
  await expect(page.getByText('Enable Profile Corrections · Auto')).toHaveCount(0);

  await toggle.check();
  await expect
    .poll(() => saves.some((s) => JSON.stringify(s).includes('"profile_enabled":true')))
    .toBe(true);
});
