import { expect, test, type Page } from '@playwright/test';
import { edgeSpeed } from '../src/lib/browse/edgeScroll';
import { DEFAULT_THRESHOLDS } from '../src/lib/gestures/thresholds';
import { settleAnimations } from './animations';
import { bulkBar, bulkCullBar, loupeToolbar, selectedNames, tile } from './browse';
import { numberedAssets } from './helpers';
import { datedAssets, dayShots, openTouchTimeline } from './timeline';
import { longPressUntil, touchDown, touchMoveTo, touchUp, type TouchPoint } from './touch';
import {
  appBar,
  expectBarDockedUnderGrid,
  expectTargets,
  open,
  selectTwo,
  tabBar,
  tapTile
} from './touchShell';

const ASSETS = datedAssets([
  ...dayShots('2026-10-31', 10, 'Bergen'),
  ...dayShots('2026-10-30', 10, 'Ålesund')
]);

const MOCKS = { assets: ASSETS, metadataPushConsented: true };

test.use({ timezoneId: 'UTC' });

function entryIndex(page: Page): Promise<number> {
  return page.evaluate(() => navigation.currentEntry?.index ?? -1);
}

async function resetFilters(page: Page): Promise<void> {
  await appBar(page)
    .getByRole('button', { name: /^Filters/ })
    .tap();
  await page.getByRole('button', { name: 'Reset all filters' }).tap();
}

async function settled(page: Page): Promise<void> {
  await page.evaluate(() => new Promise((resolve) => setTimeout(resolve)));
}

function entryId(page: Page): Promise<string> {
  return page.evaluate(() => navigation.currentEntry?.id ?? '');
}

async function centre(page: Page, name: string): Promise<TouchPoint> {
  const box = await tile(page, name).boundingBox();
  if (!box) throw new Error(`no tile ${name}`);
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

async function scrollerBounds(page: Page): Promise<{ top: number; bottom: number }> {
  return tile(page, 'IMG_0001.ARW').evaluate((node) => {
    let scroller = node.parentElement;
    while (scroller && !['auto', 'scroll'].includes(getComputedStyle(scroller).overflowY)) {
      scroller = scroller.parentElement;
    }
    if (!scroller) throw new Error('no grid scroller');
    const { top, bottom } = scroller.getBoundingClientRect();
    return { top, bottom };
  });
}

async function holdPastLongPress(page: Page, point: TouchPoint): Promise<void> {
  await page.evaluate((ms) => {
    window.addEventListener(
      'pointerdown',
      () => setTimeout(() => Object.assign(window, { longPressElapsed: true }), ms),
      { once: true }
    );
  }, DEFAULT_THRESHOLDS.longPressMs);
  await touchDown(page, point);
  await expect.poll(() => page.evaluate(() => Reflect.get(window, 'longPressElapsed'))).toBe(true);
}

async function rowGap(page: Page): Promise<TouchPoint> {
  const gap = await page.evaluate(() => {
    const boxes = [...document.querySelectorAll<HTMLElement>('[role="group"][data-name]')].map(
      (node) => node.getBoundingClientRect()
    );
    for (const left of boxes) {
      const right = boxes.find(
        (box) =>
          Math.abs(box.top - left.top) < 1 && box.left > left.right && box.left - left.right < 20
      );
      if (right) return { x: (left.right + right.left) / 2, y: left.top + left.height / 2 };
    }
    return null;
  });
  if (!gap) throw new Error('no gap between tiles');
  return gap;
}

test.describe('touch selection', () => {
  test(
    '@touch a long press picks the photo and enters select mode',
    { tag: '@phone' },
    async ({ page }) => {
      await openTouchTimeline(page, MOCKS);
      await longPressUntil(page, tile(page, 'IMG_0003.ARW'), appBar(page).getByText('1 selected'));

      await expect(page).toHaveURL(/\/photos$/);
      await expect(tile(page, 'IMG_0003.ARW')).toHaveAttribute('data-selected', 'true');
      await expect(bulkBar(page)).toBeVisible();
      await expect(
        tile(page, 'IMG_0004.ARW').getByRole('button', { name: 'Select', exact: true })
      ).toHaveCSS('opacity', '1');
    }
  );

  test('@touch dragging on after the long press selects the range in between', async ({ page }) => {
    await openTouchTimeline(page, MOCKS);
    await touchDown(page, await centre(page, 'IMG_0001.ARW'));
    await expect(appBar(page)).toContainText('1 selected');
    const end = await centre(page, 'IMG_0004.ARW');
    const { top, bottom } = await scrollerBounds(page);
    const first = await tile(page, 'IMG_0001.ARW').boundingBox();
    if (!first) throw new Error('no tile IMG_0001.ARW');
    expect(end.y).toBeGreaterThan(first.y + first.height);
    expect(edgeSpeed(end.y, top, bottom)).toBe(0);
    await touchMoveTo(page, end);
    await expect(page.getByText('+3 in range')).toBeVisible();
    await expect(tile(page, 'IMG_0003.ARW')).toHaveAttribute('data-range-preview', 'true');
    await expect(appBar(page)).toContainText('4 selected');
    await touchUp(page);

    await expect(appBar(page)).toContainText('4 selected');
    expect(await selectedNames(page)).toEqual([
      'IMG_0001.ARW',
      'IMG_0002.ARW',
      'IMG_0003.ARW',
      'IMG_0004.ARW'
    ]);
    await expect(page.getByText(/in range/)).toHaveCount(0);
  });

  test(
    '@touch a long press in a gap between photos leaves the touch to scrolling',
    { tag: '@phone' },
    async ({ page }) => {
      await openTouchTimeline(page, MOCKS);
      const gap = await rowGap(page);
      await page.evaluate(() => {
        const seen: boolean[] = [];
        Object.assign(window, { touchMovesPrevented: seen });
        window.addEventListener('touchmove', (event) => seen.push(event.defaultPrevented), {
          passive: true
        });
      });

      await holdPastLongPress(page, gap);
      await touchMoveTo(page, { x: gap.x, y: gap.y - 40 });
      await touchMoveTo(page, { x: gap.x, y: gap.y - 80 });
      await touchUp(page);

      const prevented = await page.evaluate(
        () => Reflect.get(window, 'touchMovesPrevented') as boolean[]
      );
      expect(prevented.length).toBeGreaterThan(0);
      expect(prevented).not.toContain(true);
      await expect(bulkBar(page)).toHaveCount(0);
      expect(await selectedNames(page)).toEqual([]);
    }
  );

  test(
    '@touch a tap outside select mode opens the loupe instead of picking it',
    { tag: '@phone' },
    async ({ page }) => {
      await openTouchTimeline(page, MOCKS);
      const check = tile(page, 'IMG_0002.ARW').getByRole('button', { name: 'Select', exact: true });
      await expect(check).toHaveCount(0);

      await page.getByRole('button', { name: 'Select photos' }).tap();
      await expect(check).toHaveCSS('opacity', '1');
      await appBar(page).getByRole('button', { name: 'Exit selection' }).tap();
      await expect(check).toHaveCount(0);

      await tapTile(page, 'IMG_0002.ARW');
      await expect(loupeToolbar(page).getByRole('heading')).toHaveText('IMG_0002.ARW');
      await expect(page).toHaveURL(/\/photos$/);
      expect(await selectedNames(page)).toEqual([]);
    }
  );

  test('@touch Select enters select mode, taps toggle and the X leaves it', async ({ page }) => {
    await openTouchTimeline(page, MOCKS);
    await page.getByRole('button', { name: 'Select photos' }).tap();
    await expect(appBar(page)).toContainText('0 selected');
    await expect(bulkBar(page)).toBeVisible();

    await tapTile(page, 'IMG_0002.ARW');
    await expect(appBar(page)).toContainText('1 selected');
    await expect(appBar(page).getByRole('button', { name: 'Clear selection' })).toBeVisible();
    await expect(page).toHaveURL(/\/photos$/);
    await tapTile(page, 'IMG_0002.ARW');
    await expect(appBar(page)).toContainText('0 selected');

    await appBar(page).getByRole('button', { name: 'Exit selection' }).tap();
    await expect(bulkBar(page)).toHaveCount(0);
    await expect(page.getByText(/^\d+ selected$/)).toHaveCount(0);
  });

  test('@touch @touch-smoke Back leaves select mode and stays on the page', async ({ page }) => {
    await openTouchTimeline(page, MOCKS, '/albums');
    await page.getByRole('button', { name: 'Select photos' }).tap();
    await expect(bulkBar(page)).toBeVisible();

    await page.goBack();
    await expect(bulkBar(page)).toHaveCount(0);
    await expect(page.getByText(/^\d+ selected$/)).toHaveCount(0);
    await expect(page).toHaveURL(/\/photos$/);
    await expect(page.getByRole('button', { name: 'Select photos' })).toBeVisible();

    await page.goBack();
    await expect(page).toHaveURL(/\/albums$/);
  });

  test(
    '@touch Back drops the picked photos with select mode',
    { tag: '@phone' },
    async ({ page }) => {
      await openTouchTimeline(page, MOCKS, '/albums');
      await selectTwo(page);

      await page.goBack();
      await expect(bulkBar(page)).toHaveCount(0);
      expect(await selectedNames(page)).toEqual([]);
      await expect(page).toHaveURL(/\/photos$/);
    }
  );

  test(
    '@touch the X and Back stop select all and leave select mode',
    { tag: '@phone' },
    async ({ page }) => {
      const paged = numberedAssets(4);
      const held = new Map<number, () => void>();
      await open(page, '/photos', {
        assets: paged,
        searchPages: paged.map((asset) => [asset]),
        onMetadata: async (body) => {
          if (typeof body.cursor !== 'string' || !body.sort) return;
          const pageNumber = Number(body.cursor);
          await new Promise<void>((resolve) => held.set(pageNumber, resolve));
        }
      });
      const select = page.getByRole('button', { name: 'Select photos' });
      const selectAll = appBar(page).getByRole('button', { name: 'Select all' });

      await select.tap();
      await tapTile(page, 'IMG_0001.ARW');
      await selectAll.tap();
      await expect.poll(() => held.has(2)).toBe(true);
      await appBar(page).getByRole('button', { name: 'Clear selection' }).tap();
      await expect(bulkBar(page)).toHaveCount(0);
      held.get(2)?.();
      await expect(tile(page, 'IMG_0002.ARW')).toBeVisible();
      expect(await selectedNames(page)).toEqual([]);

      await select.tap();
      await tapTile(page, 'IMG_0001.ARW');
      await selectAll.tap();
      await expect.poll(() => held.has(3)).toBe(true);
      await page.goBack();
      await expect(bulkBar(page)).toHaveCount(0);
      held.get(3)?.();
      await expect(tile(page, 'IMG_0003.ARW')).toBeVisible();
      expect(await selectedNames(page)).toEqual([]);
      await expect(page).toHaveURL(/\/photos$/);
    }
  );

  test('@touch the X leaves no extra Back step behind', { tag: '@phone' }, async ({ page }) => {
    await openTouchTimeline(page, MOCKS, '/albums');
    const before = await entryIndex(page);
    await page.getByRole('button', { name: 'Select photos' }).tap();
    await expect.poll(() => entryIndex(page)).toBe(before + 1);

    await appBar(page).getByRole('button', { name: 'Exit selection' }).tap();
    await expect(bulkBar(page)).toHaveCount(0);
    await expect.poll(() => entryIndex(page)).toBe(before);
    await expect(page).toHaveURL(/\/photos$/);

    await page.goBack();
    await expect(page).toHaveURL(/\/albums$/);
  });

  test('@touch @tablet a filter removed while selecting stays removed', async ({ page }) => {
    await openTouchTimeline(page, MOCKS);
    await page.goto('/photos?city=Bergen');
    await expect(tile(page, 'IMG_0001.ARW')).toBeVisible();
    const before = await entryIndex(page);
    await page.getByRole('button', { name: 'Select photos' }).tap();
    await expect(bulkBar(page)).toBeVisible();
    await expect.poll(() => entryIndex(page)).toBe(before + 1);

    await expect(page.getByRole('button', { name: /^Remove / })).toHaveCount(0);
    await resetFilters(page);
    await expect(page).toHaveURL(/\/photos$/);
    await expect(bulkBar(page)).toHaveCount(0);
    await settled(page);
    await expect.poll(() => entryIndex(page)).toBe(before + 2);
    await expect(page).toHaveURL(/\/photos$/);
    await expect(page.getByRole('button', { name: /^Remove / })).toHaveCount(0);
  });

  test('@touch @tablet leaving the page from select mode stays on the new page', async ({
    page
  }) => {
    await openTouchTimeline(page, MOCKS, '/albums');
    const before = await entryIndex(page);
    await page.getByRole('button', { name: 'Select photos' }).tap();
    await expect(bulkBar(page)).toBeVisible();
    await expect.poll(() => entryIndex(page)).toBe(before + 1);

    await page
      .getByRole('complementary', { name: 'Library' })
      .getByRole('link', { name: 'Favorites', exact: true })
      .tap();
    await expect(page).toHaveURL(/\/favorites$/);
    await expect(page.getByRole('heading', { name: 'Favorites' })).toBeVisible();
    await settled(page);
    await expect.poll(() => entryIndex(page)).toBe(before + 1);
    await expect(page).toHaveURL(/\/favorites$/);

    await page.goBack();
    await expect(page).toHaveURL(/\/photos$/);
    await expect(page.getByRole('heading', { name: 'Favorites' })).toHaveCount(0);
    await expect(tile(page, 'IMG_0001.ARW')).toBeVisible();
    await expect(bulkBar(page)).toHaveCount(0);
    expect(await entryIndex(page)).toBe(before);

    await page.goBack();
    await expect(page).toHaveURL(/\/albums$/);
  });

  test('@touch @tablet Back leaves select mode entered on an entry left from before a reload', async ({
    page
  }) => {
    await openTouchTimeline(page, MOCKS);
    await page.goto('/photos?city=Bergen');
    await expect(tile(page, 'IMG_0001.ARW')).toBeVisible();
    const before = await entryIndex(page);
    await page.getByRole('button', { name: 'Select photos' }).tap();
    await expect(bulkBar(page)).toBeVisible();
    await expect.poll(() => entryIndex(page)).toBe(before + 1);
    await resetFilters(page);
    await expect(page).toHaveURL(/\/photos$/);
    await expect.poll(() => entryIndex(page)).toBe(before + 2);

    await page.reload();
    await expect(page.getByTestId('day-header').first()).toBeVisible();
    await page.goBack();
    await expect(page).toHaveURL(/\/photos\?city=Bergen$/);
    await expect(tile(page, 'IMG_0001.ARW')).toBeVisible();
    const stale = await entryId(page);
    await page.getByRole('button', { name: 'Select photos' }).tap();
    await expect(bulkBar(page)).toBeVisible();
    await expect.poll(() => entryId(page)).not.toBe(stale);
    expect(await entryIndex(page)).toBe(before + 1);

    await page.goBack();
    await expect(bulkBar(page)).toHaveCount(0);
    await expect(page).toHaveURL(/\/photos\?city=Bergen$/);
    await expect.poll(() => entryIndex(page)).toBe(before);
  });

  test('@touch @phone the culling bar takes the tab bar place and the actions sit on top', async ({
    page
  }) => {
    await openTouchTimeline(page, MOCKS);
    await expect(tabBar(page)).toBeVisible();
    await selectTwo(page);

    await expect(tabBar(page)).toHaveCount(0);
    await settleAnimations(page);
    const bar = await bulkCullBar(page).boundingBox();
    const viewport = page.viewportSize();
    expect((bar?.y ?? 0) + (bar?.height ?? 0)).toBeCloseTo(viewport?.height ?? 0, 0);
    const cull = await bulkCullBar(page)
      .getByRole('button')
      .evaluateAll((all) =>
        all.filter((el) => el.checkVisibility()).map((el) => el.getAttribute('aria-label'))
      );
    expect(cull).toEqual(['Favorite (P)', 'Reject (X)', 'Colour label']);
    await expect(bulkCullBar(page).getByRole('radio')).toHaveCount(5);
    const actions = await bulkBar(page)
      .getByRole('button')
      .evaluateAll((all) =>
        all
          .filter((el) => el.checkVisibility())
          .map((el) => el.getAttribute('aria-label') ?? el.textContent?.trim())
      );
    expect(actions).toEqual([
      'Clear selection',
      'Select all',
      'Organise',
      'Edits',
      'Metadata',
      'Compare selected',
      'Export selected photos',
      'Move to Immich trash'
    ]);
    const top = bulkBar(page);
    for (const name of ['Clear selection', 'Select all', 'Export selected photos']) {
      await expectTargets(top.getByRole('button', { name, exact: true }), 44);
    }
    await expectTargets(top.getByRole('button', { name: 'Move to Immich trash' }), 44);
    for (const name of ['Organise', 'Edits', 'Metadata', 'Compare selected']) {
      await expectTargets(top.getByRole('button', { name, exact: true }), 36);
    }

    await appBar(page).getByRole('button', { name: 'Clear selection' }).tap();
    await expect(tabBar(page)).toBeVisible();
  });

  test('@touch @tablet the culling bar docks under the grid column with every label', async ({
    page
  }) => {
    await openTouchTimeline(page, MOCKS);
    await selectTwo(page);

    await expectBarDockedUnderGrid(page);
    for (const name of ['Red label', 'Purple label']) {
      await expect(bulkCullBar(page).getByRole('button', { name, exact: true })).toBeVisible();
    }
    await expect(bulkBar(page)).toHaveCount(1);
    await expect(
      bulkBar(page).getByRole('button', { name: 'Organise', exact: true })
    ).toBeVisible();
  });

  test('@touch @tablet the menus take a second row while the filter dock leaves too little width', async ({
    page
  }) => {
    await openTouchTimeline(page, MOCKS);
    await selectTwo(page);
    const bar = bulkBar(page);
    const organise = bar.getByRole('button', { name: 'Organise', exact: true });
    const clear = bar.getByRole('button', { name: 'Clear selection' });
    const rowOf = async (locator: typeof clear) => (await locator.boundingBox())?.y ?? -1;
    const filters = bar.getByRole('button', { name: /^Filters/ });
    const sameRow = async () => Math.abs((await rowOf(organise)) - (await rowOf(clear))) < 8;

    await expect.poll(sameRow).toBe(true);
    await expect(bar.getByRole('button', { name: 'Compare selected', exact: true })).toBeVisible();

    await filters.tap();
    await expect.poll(sameRow).toBe(false);
    expect(await rowOf(organise)).toBeGreaterThan(await rowOf(clear));
    await expect(bar.getByRole('button', { name: 'Compare selected', exact: true })).toBeVisible();

    await filters.tap();
    await expect.poll(sameRow).toBe(true);
  });

  test('@touch a star rates every selected photo and a second tap clears it', async ({ page }) => {
    await openTouchTimeline(page, MOCKS);
    await selectTwo(page);
    const three = bulkCullBar(page).getByRole('radio', { name: '3 stars', exact: true });
    await three.tap();

    await expect(page.getByText('Updated 2 assets')).toBeVisible();
    await expect(page.getByRole('img', { name: '3 stars' })).toHaveCount(2);
    await expect(appBar(page)).toContainText('2 selected');

    await three.tap();
    await expect(page.getByRole('img', { name: '3 stars' })).toHaveCount(0);
    await expect(appBar(page)).toContainText('2 selected');
  });

  test('@touch Favorite marks every selected photo', async ({ page }) => {
    await openTouchTimeline(page, MOCKS);
    await selectTwo(page);
    const favorite = bulkCullBar(page).getByRole('button', { name: /^Favorite/ });
    await favorite.tap();
    await expect(bulkCullBar(page).getByRole('button', { name: /^Unfavorite/ })).toHaveAttribute(
      'aria-pressed',
      'true'
    );
    await expect(appBar(page)).toContainText('2 selected');
  });

  test('@touch @phone Organise opens the album sheet', async ({ page }) => {
    await openTouchTimeline(page, MOCKS);
    await selectTwo(page);
    await bulkBar(page).getByRole('button', { name: 'Organise', exact: true }).tap();
    await page
      .getByRole('dialog', { name: 'Organise' })
      .getByRole('button', { name: 'Albums…', exact: true })
      .tap();
    const sheet = page.getByRole('dialog', { name: 'Albums' });
    await expect(sheet).toBeVisible();
    await expect(page.getByRole('dialog', { name: 'Organise' })).toHaveCount(0);
    const apply = sheet.getByRole('button', { name: 'Apply', exact: true });
    await expect(apply).toBeDisabled();
    await expect(apply).toBeInViewport();
    await sheet.getByRole('checkbox').first().tap();
    await expect(apply).toBeEnabled();
    await expect(apply).toBeInViewport();
  });

  test('@touch Edits lists the edit actions and keeps the selection on Cancel', async ({
    page
  }) => {
    await openTouchTimeline(page, MOCKS);
    await selectTwo(page);
    await bulkBar(page).getByRole('button', { name: 'Edits', exact: true }).tap();

    const sheet = page.getByRole('dialog', { name: 'Edits' });
    await expect(sheet).toBeVisible();
    await expect(sheet).toContainText('2 photos');
    for (const name of ['Apply preset…', 'Reset edits', 'Create virtual copies']) {
      await expect(sheet.getByRole('button', { name, exact: true })).toBeEnabled();
    }
    for (const name of [/^Paste edits/, /^Paste only/, /^Copy edits/]) {
      await expect(sheet.getByRole('button', { name })).toHaveCount(0);
    }

    await sheet.getByRole('button', { name: 'Cancel' }).tap();
    await expect(sheet).toHaveCount(0);
    await expect(appBar(page)).toContainText('2 selected');
  });

  test('@touch Organise opens the tag sheet', async ({ page }) => {
    await openTouchTimeline(page, MOCKS);
    await selectTwo(page);
    await bulkBar(page).getByRole('button', { name: 'Organise', exact: true }).tap();
    await page
      .getByRole('dialog', { name: 'Organise' })
      .getByRole('button', { name: 'Tags…', exact: true })
      .tap();

    const sheet = page.getByRole('dialog', { name: 'Tags' });
    await expect(sheet).toBeVisible();
    await expect(sheet.getByRole('button', { name: 'Apply', exact: true })).toBeInViewport();
  });
});
