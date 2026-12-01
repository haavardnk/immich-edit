import { expect, test } from '@playwright/test';
import type { Locator, Page } from '@playwright/test';
import { resizeSettled } from './animations';
import { ASSET_ID, ASSET_SUMMARY, gotoAsset, installMocks, makePng } from './helpers';
import { openTileLoupe } from './touch';

const BAR_WIDTHS = [768, 800, 900, 1000, 1024, 1280];

const SIZES = [
  { width: 1600, height: 832 },
  { width: 1440, height: 900 },
  { width: 1280, height: 720 },
  { width: 1024, height: 768 }
];

async function sidewaysScrollers(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const slack = 2;
    const root = document.documentElement;
    const out: string[] = [];
    if (root.scrollWidth > window.innerWidth + slack) out.push('document');
    if (root.scrollHeight > window.innerHeight + slack) out.push('document (vertical)');
    for (const el of Array.from(document.querySelectorAll<HTMLElement>('body *'))) {
      const overflowX = getComputedStyle(el).overflowX;
      if (['auto', 'scroll', 'hidden', 'clip'].includes(overflowX)) continue;
      if (el.scrollWidth <= el.clientWidth + slack) continue;
      out.push(`${el.tagName.toLowerCase()}.${el.className || '(no class)'}`);
    }
    return out;
  });
}

async function brokenControls(bar: Locator): Promise<string[]> {
  return bar.evaluate((nav) => {
    const controls = Array.from(nav.querySelectorAll<HTMLElement>('button, [role="status"]'));
    const name = (control: HTMLElement): string =>
      control.getAttribute('aria-label') ?? control.textContent?.trim() ?? '';
    const boxes = controls.map((control) => control.getBoundingClientRect());
    const out: string[] = [];
    controls.forEach((control, index) => {
      const box = boxes[index];
      if (!box) return;
      for (
        let node = control.parentElement;
        node && nav.contains(node);
        node = node.parentElement
      ) {
        if (getComputedStyle(node).overflowX === 'visible') continue;
        const frame = node.getBoundingClientRect();
        if (box.left < frame.left - 0.5 || box.right > frame.right + 0.5) {
          out.push(`${name(control)} clipped`);
          break;
        }
      }
      boxes.slice(index + 1).forEach((other, offset) => {
        const across = Math.min(box.right, other.right) - Math.max(box.left, other.left);
        const down = Math.min(box.bottom, other.bottom) - Math.max(box.top, other.top);
        if (across > 0.5 && down > 0.5) {
          out.push(`${name(control)} overlaps ${name(controls[index + offset + 1] ?? control)}`);
        }
      });
    });
    return out;
  });
}

test('the editor keeps its bars whole and fits every desktop size down to the breakpoint', async ({
  page
}) => {
  await page.setViewportSize({ width: BAR_WIDTHS[0]!, height: 800 });
  await installMocks(page);

  await gotoAsset(page);

  const bar = page.getByRole('navigation', { name: 'Editor status and view controls' });
  for (const width of BAR_WIDTHS) {
    await resizeSettled(page, { width, height: 800 });
    await expect(bar.getByRole('button', { name: /^Tags/ })).toBeInViewport({ ratio: 1 });
    await expect(bar.getByRole('button', { name: 'Hide filmstrip' })).toBeInViewport({ ratio: 1 });
    await expect.poll(() => brokenControls(bar), { message: `${width}px` }).toEqual([]);
  }

  for (const size of SIZES) {
    await resizeSettled(page, size);
    await expect(page.getByRole('button', { name: /^Back/ })).toBeVisible();
    await expect(page.getByRole('tab', { name: 'Export', exact: true })).toBeVisible();
    await expect(page.getByRole('slider', { name: 'Exposure' })).toBeVisible();
    await expect(page.getByRole('navigation', { name: 'Editor toolbar' })).toHaveCSS(
      'height',
      '48px'
    );
    await expect(bar).toHaveCSS('height', '36px');
    await expect
      .poll(() => sidewaysScrollers(page), { message: `${size.width}x${size.height}` })
      .toEqual([]);
  }

  await resizeSettled(page, { width: 768, height: 768 });
  await expect(page.getByRole('button', { name: /^Back/ })).toBeVisible();
  await expect(page.getByRole('tab', { name: 'Export', exact: true })).toBeVisible();
  await expect(page.getByRole('slider', { name: 'Exposure' })).toBeVisible();
  await page.getByRole('button', { name: 'More editor actions' }).click();
  for (const name of ['Create virtual copy', 'Hold for original', 'Compare', 'Clipping overlay']) {
    await expect(page.getByRole('button', { name, exact: true })).toBeInViewport();
  }
  await expect.poll(() => sidewaysScrollers(page)).toEqual([]);
});

test('the browse shell fits every desktop size and narrows to a toggleable 256px sidebar', async ({
  page
}) => {
  await page.setViewportSize(SIZES[0]!);
  await installMocks(page);

  await page.goto('/photos');
  await expect(page.getByRole('link').first()).toBeVisible();

  for (const size of SIZES) {
    await resizeSettled(page, size);
    await expect(page.getByRole('link', { name: /^Photos/ })).toBeVisible();
    await expect(page.getByRole('textbox', { name: 'Search your photos' })).toBeVisible();
    await expect
      .poll(() => sidewaysScrollers(page), { message: `${size.width}x${size.height}` })
      .toEqual([]);
  }

  await resizeSettled(page, { width: 800, height: 844 });

  const sidebar = page.getByRole('complementary');
  const main = page.getByRole('main');
  const visibleMainWidth = (): Promise<number> =>
    main.evaluate((element) => element.parentElement?.parentElement?.clientWidth ?? 0);
  const sidebarWidth = (): Promise<number> =>
    main.evaluate(
      (element) => element.parentElement?.parentElement?.previousElementSibling?.clientWidth ?? 0
    );
  await expect(page.getByRole('textbox', { name: 'Search your photos' })).toBeVisible();
  await expect(sidebar).toBeHidden();
  await expect.poll(visibleMainWidth).toBeGreaterThan(380);
  await expect.poll(sidebarWidth).toBe(0);
  await expect
    .poll(() => page.evaluate(() => document.elementFromPoint(100, 500)?.closest('main') !== null))
    .toBe(true);

  await page.getByRole('button', { name: 'Library' }).click();
  await expect(sidebar).toBeVisible();
  await expect(sidebar).toHaveCSS('width', '256px');
  await expect.poll(sidebarWidth).toBeGreaterThan(254);
  expect(await sidewaysScrollers(page)).toEqual([]);

  await page.getByRole('button', { name: 'Library' }).click();
  await expect(sidebar).toBeHidden();
  await expect(page.getByRole('button', { name: 'Library' })).toBeFocused();
  await expect.poll(visibleMainWidth).toBeGreaterThan(380);
  await expect.poll(sidebarWidth).toBe(0);
  await expect
    .poll(() => page.evaluate(() => document.elementFromPoint(100, 500)?.closest('main') !== null))
    .toBe(true);

  await page.getByRole('button', { name: 'Library' }).click();
  await page.getByRole('link', { name: /^Favorites/ }).click();
  await expect(page).toHaveURL('/favorites');
  await expect(sidebar).toBeHidden();
});

test('the editor resize handles persist once per committed gesture', async ({ page }) => {
  await page.addInitScript(() => {
    const state = window as unknown as Window & { editorUiWriteCount: number };
    const setItem = Storage.prototype.setItem;
    state.editorUiWriteCount = 0;
    Storage.prototype.setItem = function (key: string, value: string): void {
      if (key === 'immich-edit:editorUi') state.editorUiWriteCount += 1;
      setItem.call(this, key, value);
    };
  });
  await installMocks(page);
  await page.goto('/photos');
  await page
    .locator(`[data-name="${ASSET_SUMMARY.originalFileName}"] a[aria-label="Edit"]`)
    .evaluate((element) => (element as HTMLAnchorElement).click());
  await expect(page.getByText(ASSET_SUMMARY.originalFileName)).toBeVisible();

  const cases = [
    { name: 'Resize editor controls', axis: 'x', key: 'ArrowLeft', keyDelta: 16 },
    { name: 'Resize filmstrip', axis: 'y', key: 'ArrowUp', keyDelta: 8 }
  ] as const;
  for (const resizeCase of cases) {
    const handle = page.getByRole('slider', { name: resizeCase.name });
    const bounds = await handle.boundingBox();
    if (!bounds) throw new Error(`${resizeCase.name} has no bounds`);
    if (resizeCase.name === 'Resize editor controls') {
      expect(bounds.width).toBeGreaterThanOrEqual(8);
      expect(await handle.evaluate((element) => getComputedStyle(element, '::after').width)).toBe(
        '1px'
      );
    }
    const startValue = Number(await handle.getAttribute('aria-valuenow'));
    const centerX = bounds.x + bounds.width / 2;
    const centerY = bounds.y + bounds.height / 2;
    await page.evaluate(() => {
      (window as unknown as Window & { editorUiWriteCount: number }).editorUiWriteCount = 0;
    });
    await page.mouse.move(centerX, centerY);
    await page.mouse.down();
    await page.mouse.move(
      resizeCase.axis === 'x' ? centerX - 20 : centerX,
      resizeCase.axis === 'y' ? centerY - 20 : centerY,
      { steps: 5 }
    );
    expect(
      await page.evaluate(
        () => (window as unknown as Window & { editorUiWriteCount: number }).editorUiWriteCount
      )
    ).toBe(0);
    await page.mouse.up();
    await expect(handle).toHaveAttribute('aria-valuenow', String(startValue + 20));
    expect(
      await page.evaluate(
        () => (window as unknown as Window & { editorUiWriteCount: number }).editorUiWriteCount
      )
    ).toBe(1);

    await page.evaluate(() => {
      (window as unknown as Window & { editorUiWriteCount: number }).editorUiWriteCount = 0;
    });
    await handle.press(resizeCase.key);
    await expect(handle).toHaveAttribute(
      'aria-valuenow',
      String(startValue + 20 + resizeCase.keyDelta)
    );
    expect(
      await page.evaluate(
        () => (window as unknown as Window & { editorUiWriteCount: number }).editorUiWriteCount
      )
    ).toBe(1);
  }
});

test('develop panel state survives fullscreen and reload', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 832 });
  await installMocks(page);
  await gotoAsset(page);

  const curves = page.getByRole('button', { name: 'Curves', exact: true });
  await expect(curves).toHaveAttribute('aria-expanded', 'false');
  await curves.click();
  await expect(curves).toHaveAttribute('aria-expanded', 'true');

  await page.keyboard.press('f');
  await expect(page.getByRole('button', { name: 'Curves', exact: true })).toHaveCount(0);
  await page.keyboard.press('f');
  await expect(page.getByRole('button', { name: 'Curves', exact: true })).toHaveAttribute(
    'aria-expanded',
    'true'
  );

  await page.reload();
  await expect(page.getByRole('button', { name: 'Curves', exact: true })).toHaveAttribute(
    'aria-expanded',
    'true'
  );
});

test('the photo grid preserves mixed source orientations', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  const fixtures = [
    { id: '00000000-0000-0000-0000-000000000011', name: 'LANDSCAPE.ARW', width: 600, height: 400 },
    { id: '00000000-0000-0000-0000-000000000012', name: 'PORTRAIT.ARW', width: 400, height: 600 },
    {
      id: '00000000-0000-0000-0000-000000000013',
      name: 'ROTATED.ARW',
      width: 600,
      height: 400,
      orientation: '6'
    },
    { id: '00000000-0000-0000-0000-000000000014', name: 'SQUARE.ARW', width: 400, height: 400 },
    { id: '00000000-0000-0000-0000-000000000015', name: 'PANORAMA.ARW', width: 800, height: 300 }
  ];
  const assets = fixtures.map((fixture) => ({
    ...ASSET_SUMMARY,
    id: fixture.id,
    originalFileName: fixture.name,
    exifInfo: {
      exifImageWidth: fixture.width,
      exifImageHeight: fixture.height,
      orientation: fixture.orientation ?? null
    }
  }));
  const thumbnails = new Map(
    fixtures.map((fixture) => [
      fixture.id,
      makePng(
        fixture.orientation ? fixture.height : fixture.width,
        fixture.orientation ? fixture.width : fixture.height
      )
    ])
  );
  await installMocks(page, {
    assets,
    thumbnailRender: (id) => thumbnails.get(id) ?? makePng(1, 1)
  });

  await page.goto('/photos');

  for (const fixture of fixtures) {
    const link = page.getByRole('link', { name: fixture.name });
    const image = link.locator('img');
    await expect(link).toBeVisible();
    await expect(link.locator('..')).toHaveCSS('border-radius', '0px');
    const ratios = await image.evaluate((element) => ({
      rendered: element.clientWidth / element.clientHeight,
      source:
        (element as HTMLImageElement).naturalWidth / (element as HTMLImageElement).naturalHeight
    }));
    expect(ratios.rendered).toBeCloseTo(ratios.source, 2);
  }
  expect(await sidewaysScrollers(page)).toEqual([]);
});

test('the editor filmstrip preserves mixed source orientations', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  const fixtures = [
    { id: ASSET_ID, name: 'LANDSCAPE.ARW', width: 600, height: 400 },
    { id: '00000000-0000-0000-0000-000000000012', name: 'PORTRAIT.ARW', width: 400, height: 600 },
    {
      id: '00000000-0000-0000-0000-000000000013',
      name: 'ROTATED.ARW',
      width: 600,
      height: 400,
      orientation: '6'
    }
  ];
  const assets = fixtures.map((fixture) => ({
    ...ASSET_SUMMARY,
    id: fixture.id,
    originalFileName: fixture.name,
    exifInfo: {
      exifImageWidth: fixture.width,
      exifImageHeight: fixture.height,
      orientation: fixture.orientation ?? null
    }
  }));
  const thumbnails = new Map(
    fixtures.map((fixture) => [
      fixture.id,
      makePng(
        fixture.orientation ? fixture.height : fixture.width,
        fixture.orientation ? fixture.width : fixture.height
      )
    ])
  );
  await installMocks(page, {
    assets,
    thumbnailRender: (id) => thumbnails.get(id) ?? makePng(1, 1)
  });

  await page.goto('/photos');
  await page
    .getByRole('link', { name: 'LANDSCAPE.ARW' })
    .evaluate((element) => (element as HTMLElement).click());

  for (const fixture of fixtures) {
    const thumbnail = page.getByRole('link', { name: fixture.name });
    await expect(thumbnail).toBeVisible();
    await expect
      .poll(() =>
        thumbnail.evaluate((element) => {
          const image = element.querySelector('img');
          if (!image?.complete || image.naturalWidth === 0 || image.naturalHeight === 0) {
            return Number.POSITIVE_INFINITY;
          }
          const bounds = element.getBoundingClientRect();
          return Math.abs(bounds.width / bounds.height - image.naturalWidth / image.naturalHeight);
        })
      )
      .toBeLessThan(0.005);
  }
});

test('the mobile bulk bars keep every action reachable', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await installMocks(page);

  await page.goto('/photos');
  await page.getByRole('button', { name: 'Select photos' }).click();
  await page
    .locator('[data-name]')
    .first()
    .click({ position: { x: 20, y: 20 } });

  const bulkBar = page.getByRole('toolbar', { name: 'Selection actions' });
  const cullBar = page.getByRole('toolbar', { name: 'Culling' });
  await expect(page.locator('header[data-app-bar]')).toContainText('1 selected');
  await expect(page.getByRole('navigation', { name: 'Main' })).toHaveCount(0);
  for (const name of [
    'Organise',
    'Edits',
    'Metadata',
    'Export selected photos',
    'Move to Immich trash'
  ]) {
    await expect(bulkBar.getByRole('button', { name, exact: true })).toBeInViewport({ ratio: 1 });
  }
  await expect(bulkBar.getByRole('button', { name: 'View selected' })).toBeInViewport({ ratio: 1 });
  await expect(bulkBar.getByRole('link', { name: 'Edit selected' })).toHaveCount(0);
  for (const name of [/^Favorite/, /^Reject/, /^Colour label/]) {
    await expect(cullBar.getByRole('button', { name })).toBeInViewport({ ratio: 1 });
  }
  await expect(cullBar.getByRole('radio', { name: '5 stars' })).toBeInViewport({ ratio: 1 });
  for (const bar of [bulkBar, cullBar]) {
    const bounds = await bar.boundingBox();
    expect(bounds?.x).toBe(0);
    expect((bounds?.x ?? 0) + (bounds?.width ?? 0)).toBe(390);
  }

  await bulkBar.getByRole('button', { name: 'Organise', exact: true }).click();
  await page
    .getByRole('dialog', { name: 'Organise' })
    .getByRole('button', { name: 'Tags…' })
    .click();
  await expect(page.getByRole('button', { name: 'Apply', exact: true })).toBeInViewport();
});

for (const size of [
  { width: 390, height: 844 },
  { width: 1024, height: 768 }
]) {
  test(`the loupe chrome fits ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    await installMocks(page);
    await page.goto('/photos');

    await openTileLoupe(page, page.locator('[role="group"][data-name]').first());
    await expect(page.getByRole('button', { name: /^Back/ })).toBeInViewport();
    await expect(page.getByRole('navigation', { name: 'Photo actions' })).toBeInViewport();

    if (size.width !== 390) {
      await expect(page.getByRole('button', { name: 'Collapse filmstrip' })).toBeInViewport();
    } else {
      await expect(page.getByRole('button', { name: 'Edit', exact: true })).toBeInViewport();
      await page.getByRole('button', { name: 'More loupe actions' }).click();
      const clipping = page.getByRole('button', { name: /^Clipping overlay/ });
      await expect(clipping).toBeInViewport();
      await clipping.click();
      await expect(page.getByRole('button', { name: 'More loupe actions' })).toBeFocused();
    }

    expect(await sidewaysScrollers(page)).toEqual([]);
  });
}

test('the touch editor fits 767x800 and 390x844', async ({ page }) => {
  await page.setViewportSize({ width: 767, height: 800 });
  await installMocks(page);

  await page.goto(`/assets/${ASSET_ID}`);

  for (const size of [
    { width: 767, height: 800 },
    { width: 390, height: 844 }
  ]) {
    await resizeSettled(page, size);
    await expect(page.getByRole('tablist', { name: 'Editor modes' })).toBeVisible();
    await expect(page.getByRole('slider', { name: 'Exposure' })).toBeVisible();
    await expect(page.getByRole('tab', { name: 'Export', exact: true })).toBeHidden();
    await expect
      .poll(() => sidewaysScrollers(page), { message: `${size.width}x${size.height}` })
      .toEqual([]);
  }
});
