import { expect, test, type Locator, type Page } from '@playwright/test';
import { restingBox } from './animations';
import { ASSET_ID } from './helpers';
import { doubleTapAt, drag, tapAt } from './touch';
import { open } from './touchShell';

async function openView(page: Page, group: string, view: string): Promise<Locator> {
  await open(page, `/assets/${ASSET_ID}`);
  await expect(page.getByRole('slider', { name: 'Exposure' })).toBeVisible();
  await page
    .getByRole('tablist', { name: 'Develop groups' })
    .getByRole('tab', { name: group })
    .tap();
  await page
    .getByRole('tablist', { name: `${group} views` })
    .getByRole('tab', { name: view, exact: true })
    .tap();
  const region = page.getByRole('region', { name: view, exact: true });
  await expect(region).toBeVisible();
  return region;
}

async function boxOf(
  target: Locator
): Promise<{ x: number; y: number; width: number; height: number }> {
  await target.scrollIntoViewIfNeeded();
  const box = await target.boundingBox();
  if (!box) throw new Error('no box');
  return box;
}

async function expectCurveFits(view: Locator): Promise<number> {
  const body = view.locator('..');
  const plot = view.getByRole('application', { name: 'Curves – RGB' });
  const deletePoint = view.getByRole('button', { name: 'Delete point' });
  const frame = await restingBox(body);
  await expect
    .poll(() => body.evaluate((el) => el.scrollHeight - el.clientHeight))
    .toBeLessThanOrEqual(0);

  const plotBox = await restingBox(plot);
  const barBox = await restingBox(deletePoint);
  const cap = Math.round(plotBox.width / 1.5);
  const slack = frame.y + frame.height - (barBox.y + barBox.height) - 12;
  expect(plotBox.y).toBeGreaterThanOrEqual(frame.y);
  expect(slack).toBeGreaterThanOrEqual(-1);
  expect(plotBox.height).toBeGreaterThanOrEqual(120);
  expect(plotBox.height).toBeLessThanOrEqual(cap + 1);
  expect(Math.min(cap - plotBox.height, slack)).toBeLessThanOrEqual(1);
  return plotBox.height;
}

async function settleTray(page: Page, detent: string): Promise<void> {
  const tray = page.getByRole('region', { name: 'Adjustments' });
  const handle = page.getByRole('button', { name: 'Resize adjustments' });
  for (let step = 0; step < 2; step++) {
    const at = await tray.getAttribute('data-detent');
    if (at === detent) break;
    await handle.click();
    await expect(tray).not.toHaveAttribute('data-detent', at ?? '');
  }
  await expect(tray).toHaveAttribute('data-detent', detent);
  await expect(tray).not.toHaveAttribute('data-snapping');
}

test.describe('the touch curve fits its tray', { tag: '@touch' }, () => {
  test(
    'in both phone detents, with full height point targets',
    { tag: '@phone' },
    async ({ page }) => {
      const view = await openView(page, 'Light', 'Curve');
      await settleTray(page, 'compact');
      const compact = await expectCurveFits(view);
      await settleTray(page, 'expanded');
      expect(await expectCurveFits(view)).toBeGreaterThan(compact);

      const plot = view.getByRole('application', { name: 'Curves – RGB' });
      const box = await restingBox(plot);
      await tapAt(page, box.x + box.width * 0.5, box.y + box.height * 0.5);
      const deletePoint = view.getByRole('button', { name: 'Delete point' });
      await expect(deletePoint).toBeEnabled();
      expect((await restingBox(deletePoint)).height).toBeCloseTo(32, 0);
      const reach = await deletePoint.evaluate((el) => {
        const { left, width, top, bottom } = el.getBoundingClientRect();
        const hits = (y: number) => document.elementFromPoint(left + width / 2, y) === el;
        return { above: hits(top - 3), below: hits(bottom + 3) };
      });
      expect(reach).toEqual({ above: true, below: true });
    }
  );

  test('in phone landscape', { tag: '@phone' }, async ({ page }) => {
    const size = page.viewportSize();
    if (!size) throw new Error('no viewport');
    await page.setViewportSize({ width: size.height, height: size.width });
    const view = await openView(page, 'Light', 'Curve');
    await expect(page.locator('[data-arrangement="side"]')).toBeVisible();
    await expectCurveFits(view);
  });

  test('in the tablet inspector', { tag: '@tablet' }, async ({ page }) => {
    await expectCurveFits(await openView(page, 'Light', 'Curve'));
  });
});

test.describe('touch composite controls', { tag: ['@touch', '@phone'] }, () => {
  test('the curve adds, moves, types and deletes a point', async ({ page }) => {
    const view = await openView(page, 'Light', 'Curve');
    const plot = view.getByRole('application', { name: 'Curves – RGB' });
    const deletePoint = view.getByRole('button', { name: 'Delete point' });
    await expect(deletePoint).toBeDisabled();

    const box = await boxOf(plot);
    const x = box.x + box.width * 0.5;
    const y = box.y + box.height * 0.5;
    await tapAt(page, x, y);
    await expect(plot.locator('circle')).toHaveCount(4);
    const out = view.getByRole('button', { name: 'Edit Out value' });
    const start = Number(await out.textContent());

    await drag(page, { x: x + 15, y: y + 10 }, { x: x + 15, y: y - 40 });
    await expect.poll(async () => Number(await out.textContent())).toBeGreaterThan(start + 30);
    await expect(plot.locator('circle')).toHaveCount(4);

    await out.tap();
    const keypad = page.getByRole('region', { name: 'Out keypad' });
    for (const key of ['1', '2', '8', 'Done']) {
      await keypad.getByRole('button', { name: key, exact: true }).tap();
    }
    await expect(keypad).toHaveCount(0);
    await expect(out).toHaveText('128');

    await deletePoint.tap();
    await expect(plot.locator('circle')).toHaveCount(2);
    await expect(deletePoint).toBeDisabled();
  });

  test('a Mix band shows its modified dot', async ({ page }) => {
    const view = await openView(page, 'Color', 'Mix');
    const orange = view.getByRole('radio', { name: 'Orange' });
    await orange.tap();
    await expect(view.getByText('Orange', { exact: true })).toBeVisible();
    const box = await boxOf(view.getByRole('slider', { name: 'Saturation', exact: true }));
    const y = box.y + box.height / 2;
    await drag(page, { x: box.x + box.width / 2, y }, { x: box.x + box.width / 2 + 40, y });
    await expect(orange.locator('[data-modified-indicator]')).toHaveCount(1);
    await expect(
      view.getByRole('radio', { name: 'Red' }).locator('[data-modified-indicator]')
    ).toHaveCount(0);
  });

  test('grading shows one wheel that drags relative and resets on double-tap', async ({ page }) => {
    const view = await openView(page, 'Color', 'Grading');
    const shadows = view.getByRole('radio', { name: 'Shadows' });
    await shadows.tap();
    await expect(view.getByRole('slider', { name: 'Hue and saturation wheel' })).toHaveCount(1);
    const reset = view.getByRole('button', { name: 'Reset Shadows' });
    await expect(reset).toBeDisabled();

    const box = await boxOf(view.getByRole('slider', { name: 'Hue and saturation wheel' }));
    const centre = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    const start = { x: centre.x + box.width * 0.3, y: centre.y + box.height * 0.3 };
    await drag(page, start, { x: start.x + box.width * 0.25, y: start.y });
    await expect(view.getByText(/Saturation \d+/)).toHaveText(/Saturation [3-5]\d/);
    await expect(view.getByText(/Hue \d+°/)).toHaveText('Hue 0°');
    await expect(shadows.locator('[data-modified-indicator]')).toHaveCount(1);
    await expect(reset).toBeEnabled();

    await doubleTapAt(page, centre.x, centre.y);
    await expect(view.getByText(/Saturation \d+/)).toHaveText('Saturation 0');
    await expect(shadows.locator('[data-modified-indicator]')).toHaveCount(0);
    await expect(view.getByRole('slider', { name: 'Luminance', exact: true })).toBeVisible();
    await expect(view.getByRole('slider', { name: 'Blending' })).toBeVisible();
  });
});
