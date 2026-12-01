import { expect, test, type Locator, type Page } from '@playwright/test';
import { bulkBar, bulkCullBar, glideTo, openBulkExport, openBulkOrganise, pick } from './browse';
import { installMocks, openFilters } from './helpers';
import { datedAssets, dayShots, smallPages } from './timeline';

const ASSETS = datedAssets(
  ['31', '30', '29', '28', '27', '26'].flatMap((day) => dayShots(`2026-10-${day}`, 20, 'Bergen'))
);

const SELECTION = [
  /^Clear selection$/,
  /^Select all$/,
  /^Organise$/,
  /^Edits$/,
  /^Metadata$/,
  /^Survey selected$/,
  /^Export selected photos$/,
  /^Move to Immich trash$/
];

const CULLING = [/^(Un)?[Ff]avorite/, /^(Un)?[Rr]eject/];

const LAYOUTS = [
  { width: 1440, filters: false, dock: false, labels: true, folded: false },
  { width: 1280, filters: false, dock: false, labels: true, folded: false },
  { width: 1024, filters: false, dock: false, labels: false, folded: false },
  { width: 1024, filters: true, dock: false, labels: false, folded: true },
  { width: 1024, filters: false, dock: true, labels: false, folded: true },
  { width: 1024, filters: true, dock: true, labels: false, folded: true },
  { width: 768, filters: false, dock: false, labels: false, folded: false }
] as const;

type Layout = (typeof LAYOUTS)[number];

test.use({ timezoneId: 'UTC' });

type Held = { on: boolean; release: Array<() => void> };

async function openPhotos(page: Page, width: number, filters: boolean): Promise<Held> {
  const held: Held = { on: false, release: [] };
  await page.setViewportSize({ width, height: 900 });
  await page.clock.setFixedTime(new Date('2026-11-05T12:00:00Z'));
  await installMocks(page, {
    assets: ASSETS,
    total: 50401,
    metadataPushConsented: true,
    onMetadata: async () => {
      if (held.on) await new Promise<void>((resolve) => held.release.push(resolve));
    }
  });
  await smallPages(page, 30);
  await page.goto('/photos');
  await expect(page.getByTestId('day-header').first()).toBeVisible();
  if (filters) await openFilters(page);
  return held;
}

async function misfits(bar: Locator, bounds: 'window' | 'column'): Promise<string[]> {
  return bar.evaluate((node, within) => {
    const box = node.getBoundingClientRect();
    const column = node.closest('[data-testid="grid-column"]')?.getBoundingClientRect();
    const left = within === 'window' ? 0 : (column?.left ?? Infinity);
    const right = within === 'window' ? window.innerWidth : (column?.right ?? -Infinity);
    const out: string[] = [];
    if (box.left < left - 0.5 || box.right > right + 0.5) out.push('bar');
    const middle = box.top + box.height / 2;
    for (const control of node.querySelectorAll<HTMLElement>('button, a[href]')) {
      if (!control.checkVisibility()) continue;
      const r = control.getBoundingClientRect();
      const inside = r.left >= box.left - 0.5 && r.right <= box.right + 0.5;
      const centred = Math.abs(r.top + r.height / 2 - middle) < 2;
      if (r.width < 16 || r.height < 16 || !inside || !centred)
        out.push(control.getAttribute('aria-label') ?? control.textContent?.trim() ?? '?');
    }
    return out;
  }, bounds);
}

async function expectBarsFit(page: Page, layout: Layout): Promise<void> {
  const bar = bulkBar(page);
  const pill = bulkCullBar(page);
  for (const name of SELECTION) await expect(bar.getByRole('button', { name })).toBeVisible();
  for (const name of CULLING) await expect(pill.getByRole('button', { name })).toBeVisible();
  await expect(bar.getByText(/^\d+ selected$/)).toBeVisible();
  const surveyText = bar.getByRole('button', { name: 'Survey selected' }).getByText('Survey');
  if (layout.labels) await expect(surveyText).toBeVisible();
  else await expect(surveyText).toBeHidden();
  const rate = pill.getByRole('button', { name: 'Rate', exact: true });
  const label = pill.getByRole('button', { name: 'Colour label' });
  const stars = pill.getByRole('radio', { name: '3 stars' });
  const red = pill.getByRole('button', { name: /^Red label/ });
  if (layout.folded) {
    for (const folded of [rate, label]) await expect(folded).toBeVisible();
    for (const inline of [stars, red]) await expect(inline).toBeHidden();
  } else {
    for (const inline of [stars, red]) await expect(inline).toBeVisible();
    for (const folded of [rate, label]) await expect(folded).toBeHidden();
  }
  await expect.poll(() => misfits(bar, 'window')).toEqual([]);
  await expect.poll(() => misfits(pill, 'column')).toEqual([]);
}

for (const layout of LAYOUTS) {
  const extras = [layout.filters && 'the filter panel', layout.dock && 'the export dock']
    .filter(Boolean)
    .join(' and ');
  const where = `${layout.width}${extras ? ` with ${extras} open` : ''}`;

  test(`both bulk bars keep every control on one row at ${where}`, async ({ page }) => {
    const held = await openPhotos(page, layout.width, layout.filters);
    await pick(page, 'IMG_0001.ARW');
    await pick(page, 'IMG_0002.ARW');
    await pick(page, 'IMG_0003.ARW');
    if (layout.dock) await openBulkExport(page);
    const bar = bulkBar(page);
    await expect(bar.getByText('3 selected')).toBeVisible();
    if (layout.width >= 896) await expect(bar).toContainText('of 50401');
    await expectBarsFit(page, layout);

    held.on = true;
    await bar.getByRole('button', { name: /^Select all$/ }).click();
    await expect.poll(() => held.release.length).toBeGreaterThan(0);
    await expect(bar.getByRole('button', { name: 'Clear selection' })).toBeEnabled();
    await expectBarsFit(page, layout);
    held.on = false;
    for (const release of held.release) release();
  });
}

test('the selection bar replaces the global bar and gives it back on clear', async ({ page }) => {
  await openPhotos(page, 1440, false);
  const search = page.getByRole('navigation', { name: 'Global navigation' });
  await expect(search).toBeVisible();
  await pick(page, 'IMG_0001.ARW');
  await expect(bulkBar(page)).toBeVisible();
  await expect(search).toHaveCount(0);
  await bulkBar(page).getByRole('button', { name: 'Clear selection' }).click();
  await expect(bulkBar(page)).toHaveCount(0);
  await expect(search).toBeVisible();
});

test('Shift+B focuses the first selection action, not Clear selection', async ({ page }) => {
  await openPhotos(page, 1440, false);
  await pick(page, 'IMG_0001.ARW');
  await pick(page, 'IMG_0002.ARW');
  await page.locator('[data-name="IMG_0002.ARW"]').focus();
  await page.keyboard.press('Shift+B');
  await expect(bulkBar(page).getByRole('button', { name: 'Organise', exact: true })).toBeFocused();
});

test('one photo shows its name, View and Edit instead of Compare and Survey', async ({ page }) => {
  await openPhotos(page, 1440, false);
  await pick(page, 'IMG_0001.ARW');
  const bar = bulkBar(page);
  await expect(bar.getByText('IMG_0001.ARW')).toBeVisible();
  await expect(bar.getByRole('button', { name: 'View selected' })).toBeVisible();
  await expect(bar.getByRole('link', { name: 'Edit selected' })).toBeVisible();
  await expect(bar.getByRole('button', { name: 'Compare selected' })).toHaveCount(0);
  await expect(bar.getByRole('button', { name: 'Select all' })).toBeVisible();
});

test('the selection bar and the culling pill animate in and out', async ({ page }) => {
  await openPhotos(page, 1440, false);
  await page.evaluate(() => {
    const seen: string[] = [];
    Reflect.set(window, '__barMotion', seen);
    const animate = Element.prototype.animate;
    Element.prototype.animate = function (...args: Parameters<Element['animate']>) {
      for (const name of ['Selection actions', 'Culling', 'Global navigation']) {
        if (this.querySelector(`[aria-label="${name}"]`)) seen.push(name);
      }
      return animate.apply(this, args);
    };
  });
  const seen = () => page.evaluate(() => [...new Set(Reflect.get(window, '__barMotion'))].sort());
  const clear = () =>
    page.evaluate(() => (Reflect.get(window, '__barMotion') as string[]).splice(0));

  await pick(page, 'IMG_0001.ARW');
  await expect(bulkCullBar(page)).toBeVisible();
  await expect.poll(seen).toEqual(['Culling', 'Global navigation', 'Selection actions']);

  await clear();
  await bulkBar(page).getByRole('button', { name: 'Clear selection' }).click();
  await expect(bulkCullBar(page)).toHaveCount(0);
  await expect.poll(seen).toEqual(['Culling', 'Global navigation', 'Selection actions']);
});

test('two photos offer Compare and a third swaps it for Survey', async ({ page }) => {
  await openPhotos(page, 1440, false);
  const bar = bulkBar(page);
  await pick(page, 'IMG_0001.ARW');
  await pick(page, 'IMG_0002.ARW');
  await expect(bar.getByRole('button', { name: 'Compare selected' })).toBeVisible();
  await expect(bar.getByRole('button', { name: 'Survey selected' })).toHaveCount(0);
  await pick(page, 'IMG_0003.ARW');
  await expect(bar.getByRole('button', { name: 'Survey selected' })).toBeVisible();
  await expect(bar.getByRole('button', { name: 'Compare selected' })).toHaveCount(0);
});

test('an album keeps Remove from the album in Organise', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 900 });
  await page.clock.setFixedTime(new Date('2026-11-05T12:00:00Z'));
  const album = { id: 'album-norway', albumName: 'Norway 2026', assetIds: ASSETS.map((a) => a.id) };
  await installMocks(page, { assets: ASSETS, albums: [album], metadataPushConsented: true });
  await smallPages(page, 30);
  await page.goto('/albums/album-norway');
  await expect(page.getByTestId('day-header').first()).toBeVisible();
  const tiles = page.locator('[role="group"][data-name]');
  for (const index of [0, 1])
    await pick(page, (await tiles.nth(index).getAttribute('data-name')) ?? '');
  await expect(bulkBar(page).getByRole('button', { name: /^Remove from/ })).toHaveCount(0);

  const menu = await openBulkOrganise(page);
  await expect(menu.getByRole('button', { name: 'Albums…', exact: true })).toBeVisible();
  await expect(menu.getByRole('button', { name: 'Tags…', exact: true })).toBeVisible();
  await expect(menu.getByRole('button', { name: 'Remove from Norway 2026' })).toBeVisible();
});

test('Organise opens pickers in a flyout and keeps focus inside', async ({ page }) => {
  await openPhotos(page, 1440, false);
  await pick(page, 'IMG_0001.ARW');
  await pick(page, 'IMG_0002.ARW');
  const menu = await openBulkOrganise(page);
  const tagsRow = menu.getByRole('button', { name: 'Tags…', exact: true });
  await tagsRow.click();
  const picker = page.locator('[data-bulk-pick]');
  const search = picker.getByRole('textbox', { name: 'Search tags' });
  await expect(search).toBeFocused();
  await expect(page.locator('[data-popover-content]').getByText('2 photos')).toBeVisible();
  await expect(menu.getByRole('button', { name: 'Albums…', exact: true })).toBeVisible();

  await page.keyboard.press('ArrowLeft');
  await expect(picker).toHaveCount(0);
  await expect(tagsRow).toBeFocused();
  await page.keyboard.press('ArrowRight');
  await expect(search).toBeFocused();

  await page.keyboard.press('Escape');
  await expect(search).not.toBeFocused();
  await page.keyboard.press('Escape');
  await expect(picker).toHaveCount(0);
  await expect(tagsRow).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(menu).toHaveCount(0);

  await openBulkOrganise(page);
  await expect(picker).toHaveCount(0);
});

test('hovering a picker row opens its flyout without taking focus', async ({ page }) => {
  await openPhotos(page, 1440, false);
  await pick(page, 'IMG_0001.ARW');
  await pick(page, 'IMG_0002.ARW');
  const menu = await openBulkOrganise(page);
  const albumsRow = menu.getByRole('button', { name: 'Albums…', exact: true });
  const tagsRow = menu.getByRole('button', { name: 'Tags…', exact: true });
  const albums = page.getByRole('textbox', { name: 'Search albums' });
  const tags = page.getByRole('textbox', { name: 'Search tags' });

  await glideTo(page, albumsRow, 0.3);
  await expect(albums).toBeVisible();
  await expect(albums).not.toBeFocused();
  await expect(menu).toBeVisible();

  await glideTo(page, tagsRow, 0.3);
  await expect(tags).toBeVisible();
  await expect(albums).toHaveCount(0);

  await glideTo(page, tagsRow, 0.98);
  await glideTo(page, tags);
  await expect(tags).toBeVisible();
  await tags.click();
  await expect(tags).toBeFocused();
  await expect(menu).toBeVisible();
});

test('Tags in Organise explains a shared selection and closes the menu', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const shared = ASSETS.slice(0, 2).map((asset, index) => ({
    ...asset,
    ownerId: index === 0 ? undefined : 'partner'
  }));
  await installMocks(page, { assets: shared, metadataPushConsented: true });
  await page.goto('/photos');
  for (const asset of shared) await pick(page, asset.originalFileName);

  const menu = await openBulkOrganise(page);
  const tags = menu.getByRole('button', { name: 'Tags…', exact: true });
  await expect(tags).toHaveAttribute('aria-disabled', 'true');
  await tags.click({ force: true });
  await expect(menu).toHaveCount(0);
  await expect(page.getByText(/^Some selected photos are shared/)).toBeVisible();
  await expect(page.getByRole('textbox', { name: 'Search tags' })).toHaveCount(0);
});

test('a narrow column folds the stars into Rate and the colours into one label', async ({
  page
}) => {
  await openPhotos(page, 1024, true);
  await pick(page, 'IMG_0001.ARW');
  await pick(page, 'IMG_0002.ARW');
  await openBulkExport(page);
  const pill = bulkCullBar(page);

  await pill.getByRole('button', { name: 'Rate', exact: true }).click();
  const popover = page.locator('[data-popover-content]');
  await popover.getByRole('radio', { name: '4 stars' }).click();
  await expect(page.getByText('Updated 2 assets')).toBeVisible();
  await expect(popover).toHaveCount(0);
  await expect(pill.getByRole('button', { name: 'Rate', exact: true })).toContainText('4');
});

test('the inline pill sets and clears a label with one click', async ({ page }) => {
  await openPhotos(page, 1440, false);
  await pick(page, 'IMG_0001.ARW');
  await pick(page, 'IMG_0002.ARW');
  const red = bulkCullBar(page).getByRole('button', { name: /^Red label/ });
  await red.click();
  await expect(page.getByText('Red label on 2 photos')).toBeVisible();
  await expect(red).toHaveAttribute('aria-pressed', 'true');
  await red.click();
  await expect(red).toHaveAttribute('aria-pressed', 'false');
});
