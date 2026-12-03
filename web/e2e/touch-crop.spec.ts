import { expect, test, type Locator, type Page } from '@playwright/test';
import { restingBox } from './animations';
import { ASSET_ID, clippedBy, makePng } from './helpers';
import { drag, swipe, tapCentre, touchDown, touchMoveTo, touchUp, type TouchPoint } from './touch';
import { open } from './touchShell';

type SaveBody = { action?: string | null };

async function openCrop(page: Page, saves: SaveBody[] = []): Promise<void> {
  await open(page, `/assets/${ASSET_ID}`, {
    previewBody: makePng(60, 40),
    onSave: (body) => saves.push(body as SaveBody)
  });
  await page
    .getByRole('tablist', { name: 'Editor modes' })
    .getByRole('tab', { name: 'Crop' })
    .tap();
  await expect(page.getByRole('button', { name: 'resize nw' })).toBeVisible();
}

function dial(page: Page): Locator {
  return page.getByRole('tablist', { name: 'Dial' });
}

function tools(page: Page): Locator {
  return page.getByRole('toolbar', { name: 'Crop tools' });
}

async function centreOf(target: Locator): Promise<TouchPoint> {
  const box = await target.boundingBox();
  if (!box) throw new Error('target has no box');
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

async function sampleWidths(page: Page, target: 'crop' | 'preview'): Promise<void> {
  await page.evaluate((target) => {
    const widths: number[] = [];
    const sampling = window as unknown as { widths: number[]; widthsDone: boolean };
    sampling.widths = widths;
    sampling.widthsDone = false;
    const started = performance.now();
    const width = (): number | null => {
      if (target === 'preview') {
        const preview = document.querySelector('[data-testid="preview-image"]');
        return preview ? preview.getBoundingClientRect().width : null;
      }
      const nw = document.querySelector('[aria-label="resize nw"]');
      const se = document.querySelector('[aria-label="resize se"]');
      return nw && se ? se.getBoundingClientRect().right - nw.getBoundingClientRect().left : null;
    };
    const sample = () => {
      const w = width();
      if (w !== null) widths.push(w);
      if (performance.now() - started < 1000) requestAnimationFrame(sample);
      else sampling.widthsDone = true;
    };
    requestAnimationFrame(sample);
  }, target);
}

async function sampledWidths(page: Page): Promise<number[]> {
  await page.waitForFunction(() => (window as unknown as { widthsDone: boolean }).widthsDone);
  return page.evaluate(() => (window as unknown as { widths: number[] }).widths);
}

function expectEase(widths: number[], way: 'shrinks' | 'grows'): void {
  expect(widths.length).toBeGreaterThan(5);
  const first = widths[0] ?? 0;
  const last = widths.at(-1) ?? 0;
  const steps = widths.slice(1).map((w, i) => w - (widths[i] ?? w));
  if (way === 'shrinks') {
    expect(Math.max(...steps)).toBeLessThan(1);
    expect(last / first).toBeGreaterThan(0.8);
    expect(last / first).toBeLessThan(0.97);
  } else {
    expect(Math.min(...steps)).toBeGreaterThan(-1);
    expect(first / last).toBeGreaterThan(0.8);
    expect(first / last).toBeLessThan(0.97);
  }
}

async function pickRatio(page: Page, name: string): Promise<void> {
  const sheet = await openRatioSheet(page);
  await sheet.getByRole('button', { name, exact: true }).tap();
  await expect(sheet).toHaveCount(0);
}

async function openRatioSheet(page: Page): Promise<Locator> {
  await tools(page)
    .getByRole('button', { name: /^Aspect ratio:/ })
    .tap();
  const sheet = page.getByRole('dialog', { name: 'Aspect ratio' });
  await expect(sheet).toBeVisible();
  return sheet;
}

async function expectUnclipped(target: Locator): Promise<void> {
  expect(await clippedBy(target)).toBeLessThanOrEqual(0.5);
}

async function expectRatioCaption(page: Page, list: 'fits' | 'scrolls'): Promise<void> {
  const sheet = await openRatioSheet(page);
  await restingBox(sheet);
  await expect(sheet).toHaveAccessibleDescription('6000 × 4000 px at Original');
  const caption = sheet.getByText('6000 × 4000 px at Original', { exact: true });
  await expectUnclipped(caption);
  expect(await caption.evaluate((element) => element.scrollWidth - element.clientWidth)).toBe(0);
  const custom = sheet.getByRole('button', { name: 'Custom…' });
  await custom.scrollIntoViewIfNeeded();
  const scrolled = await custom.evaluate((element) => {
    let up = element.parentElement;
    while (up && getComputedStyle(up).overflowY !== 'auto') up = up.parentElement;
    return up?.scrollTop ?? 0;
  });
  if (list === 'scrolls') expect(scrolled).toBeGreaterThan(0);
  else expect(scrolled).toBe(0);
  await expectUnclipped(caption);
  await expectUnclipped(custom);
}

function ratioEntry(page: Page): Locator {
  return page.getByRole('region', { name: 'Custom ratio' });
}

function ratioKeys(page: Page): Locator {
  return page.getByRole('region', { name: 'Ratio keypad' });
}

async function openCustom(page: Page): Promise<void> {
  await tools(page)
    .getByRole('button', { name: /^Aspect ratio:/ })
    .tap();
  const sheet = page.getByRole('dialog', { name: 'Aspect ratio' });
  await sheet.getByRole('button', { name: 'Custom…' }).tap();
  await expect(sheet).toHaveCount(0);
  await expect(ratioKeys(page)).toBeVisible();
}

async function typeKeys(page: Page, keys: readonly string[]): Promise<void> {
  for (const key of keys) {
    const name = key === ':' ? 'Type height' : key;
    await ratioKeys(page).getByRole('button', { name, exact: true }).tap();
  }
}

async function countAnimations(page: Page, selector: string): Promise<() => Promise<number>> {
  const key = `__animations:${selector}`;
  await page.evaluate(
    ({ key, selector }) => {
      const seen: number[] = [];
      Reflect.set(window, key, seen);
      const animate = Element.prototype.animate;
      Element.prototype.animate = function (...args: Parameters<Element['animate']>) {
        if (this.matches(selector) || this.querySelector(selector)) seen.push(1);
        return animate.apply(this, args);
      };
    },
    { key, selector }
  );
  return () => page.evaluate((key) => (Reflect.get(window, key) as number[]).length, key);
}

async function sampleTrayEdge(page: Page): Promise<void> {
  await page.evaluate(() => {
    const edges: string[] = [];
    const heights: number[] = [];
    const sampling = window as unknown as {
      edges: string[];
      trayHeights: number[];
      edgesDone: boolean;
    };
    sampling.edges = edges;
    sampling.trayHeights = heights;
    sampling.edgesDone = false;
    const started = performance.now();
    const sample = () => {
      const tray = document.querySelector('section[aria-label="Adjustments"]');
      const photo = tray?.previousElementSibling;
      if (tray && photo) {
        const box = tray.getBoundingClientRect();
        edges.push(`${Math.round(box.top)}/${Math.round(photo.getBoundingClientRect().height)}`);
        heights.push(box.height);
      }
      if (performance.now() - started < 1000) requestAnimationFrame(sample);
      else sampling.edgesDone = true;
    };
    requestAnimationFrame(sample);
  });
}

async function sampledTrayEdges(page: Page): Promise<{ edges: string[]; heights: number[] }> {
  await page.waitForFunction(() => (window as unknown as { edgesDone: boolean }).edgesDone);
  return page.evaluate(() => {
    const sampling = window as unknown as { edges: string[]; trayHeights: number[] };
    return { edges: sampling.edges, heights: sampling.trayHeights };
  });
}

function distinct(values: readonly number[]): number {
  return new Set(values.map((value) => Math.round(value))).size;
}

async function expectToolsFit(page: Page): Promise<void> {
  const buttons = tools(page).getByRole('button');
  await expect(buttons).toHaveCount(10);
  const names = await buttons.evaluateAll((all) =>
    all.map((button) => (button.getAttribute('aria-label') ?? '').replace(/:.*/, ':'))
  );
  expect(names).toEqual([
    'Aspect ratio:',
    'Rotate left 90°',
    'Rotate right 90°',
    'Flip horizontal',
    'Flip vertical',
    'Crop guide:',
    'Level line',
    'Guided upright',
    'Corners',
    'Reset geometry'
  ]);
  const bar = await tools(page).boundingBox();
  if (!bar) throw new Error('crop tools have no box');
  const boxes = await buttons.evaluateAll((all) =>
    all.map((button) => {
      const box = button.getBoundingClientRect();
      const label = button.lastElementChild as HTMLElement;
      return {
        x: box.x,
        y: box.y,
        right: box.right,
        clipped: label.scrollWidth > label.clientWidth
      };
    })
  );
  for (const box of boxes) {
    expect(box.clipped).toBe(false);
    expect(box.x).toBeGreaterThanOrEqual(bar.x - 0.5);
    expect(box.right).toBeLessThanOrEqual(bar.x + bar.width + 0.5);
  }
  expect(new Set(boxes.map((box) => Math.round(box.y))).size).toBe(2);
}

test.describe('touch crop on a phone', { tag: ['@touch', '@phone'] }, () => {
  test('the dial straightens live, marks its chip and holds the original', async ({ page }) => {
    const saves: SaveBody[] = [];
    await openCrop(page, saves);
    const value = page.getByTestId('crop-dial-value');
    await expect(value).toHaveText('0.0°');
    const ruler = await centreOf(page.getByTestId('crop-dial'));
    await drag(page, ruler, { x: ruler.x - 80, y: ruler.y });
    await expect(value).not.toHaveText('0.0°');
    const levelled = await value.textContent();
    await expect.poll(() => saves.at(-1)?.action).toBe('Straighten');
    const chip = dial(page).getByRole('tab', { name: 'Straighten' });
    await expect(chip.locator('[data-modified-indicator]')).toHaveCount(1);

    await touchDown(page, await centreOf(chip));
    await expect(value).toHaveText('0.0°');
    await touchUp(page);
    await expect(value).toHaveText(levelled ?? '');

    await dial(page).getByRole('tab', { name: 'Vertical' }).tap();
    await expect(value).toHaveText('0');
  });

  test('a zoomed view keeps the crop box centred on the photo', async ({ page }) => {
    await openCrop(page);
    const ruler = await centreOf(page.getByTestId('crop-dial'));
    await drag(page, ruler, { x: ruler.x - 180, y: ruler.y });
    await expect(page.getByTestId('crop-dial-value')).not.toHaveText('0.0°');
    const width = page.viewportSize()?.width ?? 0;
    await expect
      .poll(async () => {
        const nw = await centreOf(page.getByRole('button', { name: 'resize nw' }));
        const se = await centreOf(page.getByRole('button', { name: 'resize se' }));
        return Math.round((nw.x + se.x) / 2 - width / 2);
      })
      .toBe(0);
  });

  test('dragging inside the crop moves the photo under a still frame', async ({ page }) => {
    await openCrop(page);
    await pickRatio(page, '1:1');
    const frame = async () => {
      const nw = await centreOf(page.getByRole('button', { name: 'resize nw' }));
      const se = await centreOf(page.getByRole('button', { name: 'resize se' }));
      return { x: Math.round((nw.x + se.x) / 2), y: Math.round((nw.y + se.y) / 2) };
    };
    const photo = async () =>
      Math.round((await centreOf(page.locator('.editor-stage img').first())).x);
    await expect.poll(frame).toEqual(await frame());
    const still = await frame();
    const before = await photo();

    await touchDown(page, still);
    await touchMoveTo(page, { x: still.x + 20, y: still.y });
    await touchMoveTo(page, { x: still.x + 40, y: still.y });
    await expect.poll(photo).toBeGreaterThan(before + 20);
    expect(await frame()).toEqual(still);
    await touchUp(page);
    await expect.poll(frame).toEqual(still);
    await expect.poll(photo).toBeGreaterThan(before + 20);
  });

  test('panning the photo into an edge keeps a locked ratio', async ({ page }) => {
    await openCrop(page);
    await pickRatio(page, '1:1');
    const side = async () => {
      const nw = await centreOf(page.getByRole('button', { name: 'resize nw' }));
      const se = await centreOf(page.getByRole('button', { name: 'resize se' }));
      return Math.round(((se.x - nw.x) / (se.y - nw.y)) * 100) / 100;
    };
    await expect.poll(side).toBe(1);
    const start = await centreOf(page.getByRole('button', { name: 'resize se' }));
    const from = { x: start.x - 30, y: start.y - 30 };
    await touchDown(page, from);
    for (const step of [80, 160, 240, 320]) {
      await touchMoveTo(page, { x: from.x + step, y: from.y + step / 2 });
    }
    expect(await side()).toBe(1);
    await touchUp(page);
    await expect.poll(side).toBe(1);
  });

  test('entering and leaving crop ease the photo by the fill margin only', async ({ page }) => {
    await openCrop(page);
    await pickRatio(page, '1:1');
    const modes = page.getByRole('tablist', { name: 'Editor modes' });
    await modes.getByRole('tab', { name: 'Develop' }).tap();
    await expect(page.getByRole('button', { name: 'resize nw' })).toHaveCount(0);

    await sampleWidths(page, 'crop');
    await modes.getByRole('tab', { name: 'Crop' }).tap();
    expectEase(await sampledWidths(page), 'shrinks');

    await sampleWidths(page, 'preview');
    await modes.getByRole('tab', { name: 'Develop' }).tap();
    expectEase(await sampledWidths(page), 'grows');
  });

  test('corners shows the whole photo so every corner handle is reachable', async ({ page }) => {
    await openCrop(page);
    await pickRatio(page, '1:1');
    const ruler = await centreOf(page.getByTestId('crop-dial'));
    await drag(page, ruler, { x: ruler.x - 60, y: ruler.y });
    await expect(page.getByTestId('crop-dial-value')).not.toHaveText('0.0°');

    const box = page.getByRole('button', { name: 'resize nw' });
    const framedWidth = async () => {
      const nw = await centreOf(box);
      const se = await centreOf(page.getByRole('button', { name: 'resize se' }));
      return se.x - nw.x;
    };
    const settledWidth = async () => {
      let last = Number.NaN;
      await expect
        .poll(
          async () => {
            const now = await framedWidth();
            const still = Math.abs(now - last) < 0.5;
            last = now;
            return still;
          },
          { intervals: [300] }
        )
        .toBe(true);
      return last;
    };
    const framed = await settledWidth();

    await tools(page).getByRole('button', { name: 'Corners' }).tap();
    const stage = await page.locator('.editor-stage').boundingBox();
    if (!stage) throw new Error('stage has no box');
    await expect
      .poll(async () => {
        for (let i = 1; i <= 4; i++) {
          const at = await centreOf(page.getByRole('button', { name: `perspective corner ${i}` }));
          const inside =
            at.x >= stage.x &&
            at.x <= stage.x + stage.width &&
            at.y >= stage.y &&
            at.y <= stage.y + stage.height;
          if (!inside) return false;
        }
        return true;
      })
      .toBe(true);
    expect(await framedWidth()).toBeLessThan(framed);

    await tools(page).getByRole('button', { name: 'Corners' }).tap();
    await expect(page.getByRole('button', { name: 'perspective corner 1' })).toHaveCount(0);
    expect(await settledWidth()).toBeCloseTo(framed, 0);
  });

  test('the ratio sheet, the custom keypad and the readout agree', async ({ page }) => {
    await openCrop(page);
    const readout = page.locator('[data-photo-pill]');
    await expect(readout).toHaveText(/^Original 6000 × 4000 px$/);

    await pickRatio(page, '4:3');
    await expect(readout).toHaveText(/^4:3 \d+ × \d+ px$/);
    await expect(tools(page).getByRole('button', { name: 'Aspect ratio: 4:3' })).toBeVisible();

    await tools(page).getByRole('button', { name: 'Aspect ratio: 4:3' }).tap();
    await page
      .getByRole('dialog', { name: 'Aspect ratio' })
      .getByRole('radio', { name: 'Portrait' })
      .tap();
    await expect(readout).toHaveText(/^3:4 /);
    await page
      .getByRole('dialog', { name: 'Aspect ratio' })
      .getByRole('button', { name: 'Custom…' })
      .tap();

    const entry = ratioEntry(page);
    await expect(ratioKeys(page)).toBeVisible();
    await expect(entry.getByRole('textbox', { name: 'Ratio width' })).toHaveValue('3');
    await ratioKeys(page).getByRole('button', { name: 'Clear' }).tap();
    await typeKeys(page, ['2', '1', ':', '9']);
    await expect(entry.getByRole('textbox', { name: 'Ratio height' })).toHaveValue('9');
    await expect(readout).toHaveText(/^3:4 /);
    await ratioKeys(page).getByRole('button', { name: 'Done' }).tap();
    await expect(ratioKeys(page)).toHaveCount(0);
    await expect(entry).toHaveCount(0);
    await expect(readout).toHaveText(/^21:9 \d+ × \d+ px$/);
  });

  for (const detent of ['compact', 'expanded']) {
    test(`the custom ratio keeps the photo and tray edge still at ${detent} and Done closes it`, async ({
      page
    }) => {
      await openCrop(page);
      const tray = page.getByRole('region', { name: 'Adjustments' });
      const modes = page.getByRole('tablist', { name: 'Editor modes' });
      const readout = page.locator('[data-photo-pill]');
      if ((await tray.getAttribute('data-detent')) !== detent) {
        await page.getByRole('button', { name: 'Resize adjustments' }).tap();
      }
      await expect(tray).toHaveAttribute('data-detent', detent);
      await expect(tray).not.toHaveAttribute('data-snapping');
      const start = (await tray.boundingBox())?.height ?? 0;
      const fades = await countAnimations(page, 'section[aria-label="Ratio keypad"]');

      await sampleTrayEdge(page);
      await openCustom(page);
      await expect.poll(fades).toBeGreaterThan(0);
      const opening = await sampledTrayEdges(page);
      expect(new Set(opening.edges).size).toBe(1);
      expect(distinct(opening.heights)).toBe(2);
      await expect(modes).toHaveCount(0);
      await expect(tray).toHaveAttribute('data-detent', detent);

      const entry = ratioEntry(page);
      const fits = await entry.evaluate((node) => {
        const box = node.getBoundingClientRect();
        const frame = node.closest('section[aria-label="Adjustments"]')?.getBoundingClientRect();
        return frame !== undefined && box.bottom <= frame.bottom + 1;
      });
      expect(fits).toBe(true);
      const row = entry.getByLabel('Presets');
      const chips = row.getByRole('button');
      await expect(chips).toHaveCount(6);
      const rowBox = await row.boundingBox();
      const save = await entry.getByRole('button', { name: 'Save ratio' }).boundingBox();
      const boxes = await chips.evaluateAll((all) =>
        all.map((chip) => {
          const box = chip.getBoundingClientRect();
          return { x: box.x, y: box.y, right: box.right, width: box.width, height: box.height };
        })
      );
      if (!rowBox || !save) throw new Error('preset row has no box');
      expect(boxes[0]?.x).toBeCloseTo(rowBox.x, 0);
      expect(boxes.at(-1)?.right).toBeCloseTo(rowBox.x + rowBox.width, 0);
      expect(distinct(boxes.map((box) => box.width))).toBe(1);
      const last = boxes.at(-1);
      if (!last) throw new Error('no preset chips');
      expect(save.x).toBeGreaterThan(last.right);
      expect(save.y + save.height / 2).toBeCloseTo(last.y + last.height / 2, 0);

      const opened = await fades();
      await sampleTrayEdge(page);
      const done = ratioKeys(page).getByRole('button', { name: 'Done' });
      await expect(done).toBeEnabled();
      await done.tap();
      await expect(ratioKeys(page)).toHaveCount(0);
      const closing = await sampledTrayEdges(page);
      expect(new Set(closing.edges)).toEqual(new Set(opening.edges));
      expect(distinct(closing.heights)).toBe(2);
      expect(await fades()).toBeGreaterThan(opened);
      await expect(modes).toBeVisible();
      await expect(readout).toHaveText(/^Original /);
      await expect(tray).toHaveAttribute('data-detent', detent);
      expect((await tray.boundingBox())?.height).toBeCloseTo(start, 0);
    });
  }

  test('the tray handle resizes the custom ratio tray and only Done closes it', async ({
    page
  }) => {
    await openCrop(page);
    const tray = page.getByRole('region', { name: 'Adjustments' });
    const handle = page.getByRole('button', { name: 'Resize adjustments' });
    const photo = () =>
      tray.evaluate((node) => node.previousElementSibling?.getBoundingClientRect().height ?? 0);
    await expect(tray).toHaveAttribute('data-detent', 'compact');
    await handle.tap();
    await expect(tray).toHaveAttribute('data-detent', 'expanded');
    await expect(tray).not.toHaveAttribute('data-snapping');
    const expandedPhoto = await photo();
    await handle.tap();
    await expect(tray).toHaveAttribute('data-detent', 'compact');
    await expect(tray).not.toHaveAttribute('data-snapping');
    const compactPhoto = await photo();

    await openCustom(page);
    await typeKeys(page, ['2', '1', ':', '9']);
    expect(await photo()).toBeCloseTo(compactPhoto, 0);
    await sampleTrayEdge(page);
    await handle.tap();
    await expect(tray).toHaveAttribute('data-detent', 'expanded');
    await expect(ratioKeys(page)).toBeVisible();
    await expect(tray).not.toHaveAttribute('data-snapping');
    expect(new Set((await sampledTrayEdges(page)).edges).size).toBeGreaterThan(3);
    expect(await photo()).toBeCloseTo(expandedPhoto, 0);
    await expect(ratioEntry(page).getByRole('textbox', { name: 'Ratio height' })).toHaveValue('9');

    const grip = await handle.boundingBox();
    if (!grip) throw new Error('handle has no box');
    const from = { x: grip.x + grip.width / 2, y: grip.y + grip.height / 2 };
    await drag(page, from, { x: from.x, y: from.y + 600 });
    await expect(tray).toHaveAttribute('data-detent', 'compact');
    await expect(ratioKeys(page)).toBeVisible();
    await expect(tray).not.toHaveAttribute('data-snapping');
    expect(await photo()).toBeCloseTo(compactPhoto, 0);

    await sampleTrayEdge(page);
    await ratioKeys(page).getByRole('button', { name: 'Done' }).tap();
    await expect(ratioKeys(page)).toHaveCount(0);
    expect(new Set((await sampledTrayEdges(page)).edges).size).toBe(1);
    await expect(page.locator('[data-photo-pill]')).toHaveText(/^21:9 /);
  });

  test('a tap on the photo applies the typed ratio and a swipe down drops it', async ({ page }) => {
    const saves: SaveBody[] = [];
    await openCrop(page, saves);
    const readout = page.locator('[data-photo-pill]');
    const aspectSaves = () => saves.filter((save) => save.action === 'Aspect ratio').length;
    await openCustom(page);
    await typeKeys(page, ['2', '1', ':', '9']);
    await expect(readout).toHaveText(/^Original /);

    await tapCentre(page, page.locator('.editor-stage'));
    await expect(ratioKeys(page)).toHaveCount(0);
    await expect(readout).toHaveText(/^21:9 /);
    await expect(page.getByRole('tablist', { name: 'Editor modes' })).toBeVisible();
    await expect.poll(aspectSaves).toBe(1);

    await openCustom(page);
    await expect(ratioEntry(page).getByRole('textbox', { name: 'Ratio width' })).toHaveValue('21');
    await ratioKeys(page).getByRole('button', { name: 'Clear' }).tap();
    await typeKeys(page, ['3', ':', '1']);
    const keys = await centreOf(ratioKeys(page));
    await swipe(page, keys, { x: keys.x, y: keys.y + 120 });
    await expect(ratioKeys(page)).toHaveCount(0);
    await expect(readout).toHaveText(/^21:9 /);
    expect(aspectSaves()).toBe(1);
  });

  test('swapping the sides of the locked ratio turns the crop on Done', async ({ page }) => {
    await openCrop(page);
    await pickRatio(page, '3:2');
    const readout = page.locator('[data-photo-pill]');
    await expect(readout).toHaveText(/^3:2 /);
    await openCustom(page);
    await ratioEntry(page).getByRole('button', { name: 'Swap width and height' }).tap();
    await ratioKeys(page).getByRole('button', { name: 'Done' }).tap();
    await expect(ratioKeys(page)).toHaveCount(0);
    await expect(readout).toHaveText(/^2:3 /);
  });

  test('the custom ratio keeps its typed sides through a rotation', async ({ page }) => {
    await openCrop(page);
    await openCustom(page);
    await ratioKeys(page).getByRole('button', { name: 'Clear' }).tap();
    await typeKeys(page, ['2', '1']);
    const size = page.viewportSize();
    if (!size) throw new Error('no viewport');
    await page.setViewportSize({ width: size.height, height: size.width });
    await expect(page.locator('[data-arrangement="side"]')).toBeVisible();

    const entry = ratioEntry(page);
    await expect(entry.getByRole('textbox', { name: 'Ratio width' })).toHaveValue('21');
    const aside = page.getByRole('complementary', { name: 'Adjustments' });
    await expect(aside.getByRole('region', { name: 'Ratio keypad' })).toBeVisible();
    await expect(aside.getByRole('region', { name: 'Custom ratio' })).toBeVisible();
    await expect(entry.getByRole('button', { name: 'Save ratio' })).toHaveText('');
    await expect(dial(page)).toHaveCount(0);

    await typeKeys(page, [':', '9']);
    await ratioKeys(page).getByRole('button', { name: 'Done' }).tap();
    await expect(ratioKeys(page)).toHaveCount(0);
    await expect(page.locator('[data-photo-pill]')).toHaveText(/^21:9 /);
    await expect(dial(page)).toBeVisible();
  });

  test('rotating turns a locked crop with the photo under perspective', async ({ page }) => {
    await openCrop(page);
    await pickRatio(page, '3:2');
    const readout = page.locator('[data-photo-pill]');
    await expect(readout).toHaveText(/^3:2 \d+ × \d+ px$/);
    await dial(page).getByRole('tab', { name: 'Aspect' }).tap();
    const ruler = await centreOf(page.getByTestId('crop-dial'));
    await drag(page, ruler, { x: ruler.x - 120, y: ruler.y });
    await expect(page.getByTestId('crop-dial-value')).not.toHaveText('0');

    await tools(page).getByRole('button', { name: 'Rotate right 90°' }).tap();
    await expect(readout).toHaveText(/^2:3 \d+ × \d+ px$/);
    const size = /(\d+) × (\d+) px$/.exec((await readout.textContent()) ?? '');
    expect(Number(size?.[1]) / Number(size?.[2])).toBeCloseTo(2 / 3, 2);
  });

  test('the ratio sheet keeps its size caption above the list', async ({ page }) => {
    await openCrop(page);
    await expectRatioCaption(page, 'fits');
  });

  test('the tool row flips, cycles the guide, resets, and swaps the dial for upright', async ({
    page
  }) => {
    await openCrop(page);
    await expectToolsFit(page);
    const readout = page.locator('[data-photo-pill]');
    await tools(page).getByRole('button', { name: 'Rotate right 90°' }).tap();
    await expect(readout).toHaveText(/^Original 4000 × 6000 px$/);
    await tools(page).getByRole('button', { name: 'Rotate left 90°' }).tap();
    await expect(readout).toHaveText(/^Original 6000 × 4000 px$/);
    const flipV = tools(page).getByRole('button', { name: 'Flip vertical' });
    await flipV.tap();
    await expect(flipV).toHaveAttribute('aria-pressed', 'true');
    const reset = tools(page).getByRole('button', { name: 'Reset geometry' });
    await reset.tap();
    await expect(reset).toBeDisabled();
    await expect(flipV).toHaveAttribute('aria-pressed', 'false');

    const guide = page.getByTestId('crop-guide');
    const guideButton = tools(page).getByRole('button', { name: /^Crop guide: / });
    await expect(guideButton).toHaveAccessibleName('Crop guide: Rule of thirds');
    for (const [mode, turn, name, label] of [
      ['golden', null, 'Golden ratio', 'Golden'],
      ['spiral', '0', 'Golden spiral', 'Spiral'],
      ['spiral', '1', 'Golden spiral, mirrored', 'Spiral ↔'],
      ['diagonal', null, 'Diagonals', 'Diagonals'],
      ['triangle', '0', 'Golden triangle', 'Triangle'],
      ['triangle', '1', 'Golden triangle, mirrored', 'Triangle ↔'],
      ['grid', null, 'Grid', 'Grid'],
      ['off', null, 'No guide', 'None'],
      ['thirds', null, 'Rule of thirds', 'Thirds']
    ] as const) {
      await guideButton.tap();
      await expect(guideButton).toHaveAccessibleName(`Crop guide: ${name}`);
      await expect(guideButton).toHaveText(label);
      await expect(guide).toHaveAttribute('data-mode', mode);
      if (turn === null) await expect(guide).not.toHaveAttribute('data-turn');
      else await expect(guide).toHaveAttribute('data-turn', turn);
    }

    await tools(page).getByRole('button', { name: 'Guided upright' }).tap();
    await expect(page.getByTestId('upright-surface')).toBeVisible();
    const tray = page.getByRole('region', { name: 'Guided upright' });
    await expect(tray).toContainText(/Vertical 0 of 2\s*·\s*Horizontal 0 of 2/);
    await expect(dial(page)).toHaveCount(0);
    await tray.getByRole('button', { name: 'Done drawing' }).tap();
    await expect(dial(page)).toBeVisible();
    await expect(page.getByTestId('upright-surface')).toHaveCount(0);
  });

  test('crop keeps the tray detent and height of the other modes', async ({ page }) => {
    await open(page, `/assets/${ASSET_ID}`, { previewBody: makePng(60, 40) });
    const tray = page.getByRole('region', { name: 'Adjustments' });
    const handle = page.getByRole('button', { name: 'Resize adjustments' });
    const modes = page.getByRole('tablist', { name: 'Editor modes' });
    const height = async () => (await tray.boundingBox())?.height;
    const enter = async (name: string) => {
      const tab = modes.getByRole('tab', { name });
      if ((await tab.getAttribute('aria-selected')) !== 'true') await tab.tap();
      await expect(tab).toHaveAttribute('aria-selected', 'true');
    };
    const settle = async (detent: string) => {
      for (let step = 0; step < 2; step++) {
        const at = await tray.getAttribute('data-detent');
        if (at === detent) break;
        await handle.click();
        await expect(tray).not.toHaveAttribute('data-detent', at ?? '');
      }
      await expect(tray).toHaveAttribute('data-detent', detent);
      await expect(tray).not.toHaveAttribute('data-snapping');
    };

    for (const detent of ['expanded', 'compact']) {
      await enter('Develop');
      await settle(detent);
      const develop = await height();

      await enter('Crop');
      await expect(tray).toHaveAttribute('data-detent', detent);
      await expect(tray).not.toHaveAttribute('data-snapping');
      await expect.poll(height).toBe(develop);
      await expect(dial(page)).toBeInViewport();
      await expect(tools(page)).toBeInViewport({ ratio: 1 });
      const bottom = async (target: Locator) => {
        const box = await target.boundingBox();
        return box ? box.y + box.height : 0;
      };
      expect(await bottom(tray)).toBeCloseTo(await bottom(tools(page)), -1.5);
    }

    for (const mode of ['Masks', 'Retouch', 'Presets', 'Develop']) {
      await enter(mode);
      await expect(tray).toHaveAttribute('data-detent', 'compact');
    }

    await settle('expanded');
    await enter('Develop');
    await expect(tray).toHaveAttribute('data-detent', 'expanded');
  });

  test('the crop tools stay reachable beside the photo in landscape', async ({ page }) => {
    const size = page.viewportSize();
    if (!size) throw new Error('no viewport');
    await page.setViewportSize({ width: size.height, height: size.width });
    await openCrop(page);
    await expect(page.locator('[data-arrangement="side"]')).toBeVisible();
    await expect(dial(page)).toBeVisible();
    await expectToolsFit(page);
    await pickRatio(page, '1:1');
    await expect(tools(page).getByRole('button', { name: 'Aspect ratio: 1:1' })).toBeVisible();
  });

  test('the ratio sheet keeps its size caption in landscape', async ({ page }) => {
    const size = page.viewportSize();
    if (!size) throw new Error('no viewport');
    await page.setViewportSize({ width: size.height, height: size.width });
    await openCrop(page);
    await expectRatioCaption(page, 'scrolls');
  });
});

test.describe('touch crop on a tablet', { tag: ['@touch', '@tablet'] }, () => {
  test('the inspector holds the dial and the crop tools', async ({ page }) => {
    await openCrop(page);
    await expect(page.locator('[data-arrangement="inspector"]')).toBeVisible();
    await expect(dial(page)).toBeVisible();
    await expectToolsFit(page);
    await tools(page).getByRole('button', { name: 'Level line' }).tap();
    await expect(tools(page).getByRole('button', { name: 'Level line' })).toHaveAttribute(
      'aria-pressed',
      'true'
    );
    await expect(page.getByTestId('straighten-surface')).toBeVisible();
  });

  test('the custom ratio takes the place of the dial and tools in the inspector', async ({
    page
  }) => {
    await openCrop(page);
    const entryFades = await countAnimations(page, 'section[aria-label="Custom ratio"]');
    const toolFades = await countAnimations(page, '[aria-label="Crop tools"]');
    await openCustom(page);
    await expect.poll(entryFades).toBeGreaterThan(0);
    await expect(dial(page)).toHaveCount(0);
    await expect(tools(page)).toHaveCount(0);
    const aside = await page.getByRole('complementary', { name: 'Adjustments' }).boundingBox();
    const entry = await ratioEntry(page).boundingBox();
    const keys = await ratioKeys(page).boundingBox();
    if (!aside || !entry || !keys) throw new Error('inspector has no box');
    expect(entry.y - aside.y).toBeLessThan(24);
    expect(keys.y + keys.height).toBeCloseTo(aside.y + aside.height, 0);
    expect(keys.x).toBeGreaterThanOrEqual(aside.x);

    const closing = await toolFades();
    await ratioKeys(page).getByRole('button', { name: 'Done' }).tap();
    await expect(ratioKeys(page)).toHaveCount(0);
    await expect(dial(page)).toBeVisible();
    await expect.poll(toolFades).toBeGreaterThan(closing);
    await expect(tools(page).getByRole('button', { name: /^Aspect ratio:/ })).toBeFocused();
    await expectToolsFit(page);
  });
});
