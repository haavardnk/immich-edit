import { expect, test, type Locator, type Page } from '@playwright/test';
import { restingBox } from './animations';
import { ASSET_ID } from './helpers';
import { drag } from './touch';
import { open } from './touchShell';

const GROUPS = ['Film', 'B&W', 'Portrait', 'Travel', 'Night'];

const PRESETS = Array.from({ length: 30 }, (_, index) => ({
  id: `preset-${index}`,
  name: `Look ${index}`,
  group_name: GROUPS[index % GROUPS.length] ?? null,
  manifest: {},
  created_at: '2024-01-01T00:00:00Z',
  updated_at: '2024-01-01T00:00:00Z'
}));

async function openMode(page: Page, mode: string | null): Promise<void> {
  await open(page, `/assets/${ASSET_ID}`, { presets: PRESETS });
  await expect(page.getByRole('navigation', { name: 'Editor toolbar' })).toBeVisible();
  if (mode) {
    await page
      .getByRole('tablist', { name: 'Editor modes' })
      .getByRole('tab', { name: mode })
      .tap();
  }
}

async function swipeUp(page: Page, target: Locator): Promise<void> {
  const box = await restingBox(target);
  const from = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  await drag(page, from, { x: from.x, y: from.y - 30 });
}

async function expectHorizontalOnly(
  page: Page,
  row: Locator,
  chip: Locator,
  edge = 3
): Promise<void> {
  await restingBox(row);
  const fit = await row.evaluate((el) => ({ scroll: el.scrollHeight, client: el.clientHeight }));
  expect(fit.scroll).toBeLessThanOrEqual(fit.client);

  await restingBox(chip);
  const reach = await chip.evaluate((el, edge) => {
    const { left, width, top, bottom } = el.getBoundingClientRect();
    const x = left + width / 2;
    const hits = (y: number) => document.elementFromPoint(x, y)?.closest('button') === el;
    return { above: hits(top - edge), below: hits(bottom + edge) };
  }, edge);
  expect(reach).toEqual({ above: true, below: true });

  await swipeUp(page, row);
  expect(await row.evaluate((el) => el.scrollTop)).toBe(0);
}

function tabRow(page: Page, name: string): [Locator, Locator] {
  const row = page.getByRole('tablist', { name });
  return [row, row.getByRole('tab').first()];
}

test.describe('touch chip rows scroll only sideways', { tag: '@touch' }, () => {
  test('Develop groups', { tag: '@phone' }, async ({ page }) => {
    await openMode(page, null);
    await expectHorizontalOnly(page, ...tabRow(page, 'Develop groups'));
  });

  test('Preset groups, while a vertical swipe on them still scrolls the tray', async ({ page }) => {
    await openMode(page, 'Presets');
    const [row, chip] = tabRow(page, 'Preset groups');
    const tray = page.getByRole('region', { name: 'Presets' }).locator('..');
    await expect.poll(() => tray.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
    expect(await tray.evaluate((el) => el.scrollTop)).toBe(0);

    await expectHorizontalOnly(page, row, chip);
    await expect.poll(() => tray.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
  });

  test('Crop dial', async ({ page }) => {
    await openMode(page, 'Crop');
    await expectHorizontalOnly(page, ...tabRow(page, 'Dial'));
  });

  test('Color grading regions', { tag: '@phone' }, async ({ page }) => {
    await openMode(page, null);
    await page
      .getByRole('tablist', { name: 'Develop groups' })
      .getByRole('tab', { name: 'Color' })
      .tap();
    await page
      .getByRole('tablist', { name: 'Color views' })
      .getByRole('tab', { name: 'Grading' })
      .tap();
    const row = page.getByRole('radiogroup', { name: 'Colour grading region' });
    await expectHorizontalOnly(page, row, row.getByRole('radio').first(), 5);
  });

  test('Custom ratio presets', async ({ page }) => {
    await openMode(page, 'Crop');
    await page
      .getByRole('toolbar', { name: 'Crop tools' })
      .getByRole('button', { name: /^Aspect ratio/ })
      .tap();
    await page
      .getByRole('dialog', { name: 'Aspect ratio' })
      .getByRole('button', { name: 'Custom…' })
      .tap();
    const row = page
      .getByRole('region', { name: 'Custom ratio' })
      .locator('[aria-label="Presets"]');
    await expectHorizontalOnly(page, row, row.getByRole('button').first());
  });
});
