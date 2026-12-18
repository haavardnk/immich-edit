import fs from 'node:fs';
import path from 'node:path';
import { expect, test, type Locator, type Page } from '@playwright/test';
import { settledValue } from './animations';
import { emulateHdrScreen } from './hdrScreen';
import { gotoAsset, installMocks } from './helpers';
import { webgpu } from './webgpu';

const web = path.resolve(import.meta.dirname, '..');
const fixtures = path.join(web, 'e2e/fixtures/render/fit');
const spec = JSON.parse(fs.readFileSync(path.join(fixtures, 'case.json'), 'utf8'));
const dcp = path.join(web, '../crates/backend/assets/dcp', spec.dcp);
const FRAME = { timeout: 60_000 };
const PAST_VIEW_DEBOUNCE_MS = 500;

test.use(webgpu);
test.describe.configure({ timeout: 180_000 });

function renderPosts(page: Page): string[] {
  const posts: string[] = [];
  page.on('request', (req) => {
    const name = new URL(req.url()).pathname.split('/').pop();
    if (req.method() !== 'POST' || (name !== 'preview' && name !== 'source')) return;
    posts.push(name === 'source' && req.postDataJSON()?.roi ? 'tile' : name);
  });
  return posts;
}

async function serveFixture(page: Page): Promise<void> {
  await installMocks(page, { renderer: 'browser' });
  await page.route(/\/api\/assets\/[^/]+\/source$/, (route) =>
    route.fulfill({
      path: path.join(fixtures, 'source.iesr'),
      contentType: 'application/vnd.immich-edit.source',
      headers: { 'x-source-dcp': 'fixture' }
    })
  );
  await page.route('**/api/dcp/fixture/raw', (route) =>
    route.fulfill({ path: dcp, contentType: 'application/octet-stream' })
  );
}

function pixels(canvas: Locator): () => Promise<string> {
  return () => canvas.evaluate((c: HTMLCanvasElement) => c.toDataURL());
}

async function restingPixels(canvas: Locator): Promise<string> {
  const blank = await canvas.evaluate((c: HTMLCanvasElement) => {
    const empty = document.createElement('canvas');
    empty.width = c.width;
    empty.height = c.height;
    return empty.toDataURL();
  });
  return settledValue(pixels(canvas), {
    ...FRAME,
    intervals: [250],
    accept: (now) => now !== blank
  });
}

async function nudgeExposure(page: Page): Promise<void> {
  await page.getByRole('slider', { name: 'Exposure', exact: true }).focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
}

test('a display slider renders in the browser without a server round trip', async ({ page }) => {
  const complaints: string[] = [];
  page.on('console', (msg) => {
    if (msg.type() === 'error') complaints.push(msg.text());
  });
  const posts = renderPosts(page);
  await serveFixture(page);
  await gotoAsset(page);

  const canvas = page.locator('canvas[data-testid="preview-image"]');
  await expect(canvas).toBeVisible(FRAME);
  await expect.poll(() => posts).toEqual(['source']);
  const before = await pixels(canvas)();

  posts.length = 0;
  await nudgeExposure(page);
  await expect.poll(pixels(canvas), FRAME).not.toBe(before);
  await page.waitForTimeout(PAST_VIEW_DEBOUNCE_MS);

  expect(posts).toEqual([]);
  expect(complaints).toEqual([]);
});

test('at 1:1 a slider tick posts nothing and a pan posts one tile', async ({ page }) => {
  const posts = renderPosts(page);
  await serveFixture(page);
  await gotoAsset(page);
  const base = page.locator('canvas[data-testid="preview-image"]');
  await expect(base).toBeVisible(FRAME);

  await base.dblclick();
  const tile = page.locator('canvas[data-testid="view-render"]');
  await expect(tile).toBeVisible(FRAME);
  await expect.poll(() => posts.filter((p) => p === 'tile').length, FRAME).toBe(1);
  const before = await restingPixels(tile);

  posts.length = 0;
  await nudgeExposure(page);
  await expect.poll(pixels(tile), FRAME).not.toBe(before);
  await page.waitForTimeout(PAST_VIEW_DEBOUNCE_MS);
  expect(posts).toEqual([]);

  await base.hover();
  await page.mouse.wheel(400, 0);
  await expect.poll(() => posts, FRAME).toEqual(['tile']);
  await page.waitForTimeout(PAST_VIEW_DEBOUNCE_MS);
  expect(posts).toEqual(['tile']);
});

test('an hdr photo renders in the browser as a gain-map image, its range and scopes', async ({
  page
}) => {
  const posts = renderPosts(page);
  await emulateHdrScreen(page);
  await serveFixture(page);
  await gotoAsset(page);
  await expect(page.locator('canvas[data-testid="preview-image"]')).toBeVisible(FRAME);

  await page.getByRole('button', { name: 'HDR', exact: true }).click();
  await page.getByLabel('Enable HDR').check();
  const image = page.locator('img[data-testid="preview-image"]');
  await expect(image).toHaveAttribute('src', /^blob:/, FRAME);
  const marks = await image.evaluate(async (img: HTMLImageElement) => {
    const bytes = await (await fetch(img.src)).arrayBuffer();
    const text = new TextDecoder('latin1').decode(bytes);
    return {
      hdrgm: text.includes('hdrgm:Version'),
      iso: text.includes('urn:iso:std:iso:ts:21496:-1')
    };
  });
  expect(marks).toEqual({ hdrgm: true, iso: true });
  await expect(page.locator('[data-hdr-badge]')).toBeVisible();

  await page.getByLabel('Show HDR range').check();
  await expect(page.locator('canvas[data-testid="preview-image"]')).toBeVisible(FRAME);
  await expect(page.getByTestId('hdr-range-legend')).toBeVisible();
  await page.keyboard.press('s');
  const floating = page.getByTestId('floating-scope');
  await expect(floating.getByTestId('histogram-hdr-zone')).toBeVisible(FRAME);
  await floating.click();
  await expect(floating).toHaveAccessibleName('Waveform overlay');
  await expect(floating.getByTestId('waveform-hdr-band')).toBeVisible(FRAME);
  expect(posts).toEqual(['source']);
});

const fallbacks: [string, (page: Page) => Promise<void>][] = [
  [
    'without WebGPU',
    async (page) => {
      await page.addInitScript(() =>
        Object.defineProperty(Navigator.prototype, 'gpu', { get: () => undefined })
      );
    }
  ],
  [
    'when the renderer fails to start',
    async (page) => {
      await page.route(/web_render_bg[^/]*\.wasm$/, (route) => route.fulfill({ status: 404 }));
    }
  ]
];

for (const [when, breakRenderer] of fallbacks) {
  test(`previews fall back to the server ${when}`, async ({ page }) => {
    const posts = renderPosts(page);
    await breakRenderer(page);
    await installMocks(page, { renderer: 'browser' });
    await gotoAsset(page);

    await expect.poll(() => posts).toContain('preview');
    expect(posts).not.toContain('source');
    await expect(page.locator('img[data-testid="preview-image"]')).toBeVisible();
    await expect(page.locator('canvas[data-testid="preview-image"]')).toHaveCount(0);
  });
}
