import { expect, test, type Page } from '@playwright/test';
import { nameMismatches, settledAxe } from './axeHelpers';
import { glideTo, slideTo } from './browse';
import {
  ASSET_ID,
  DEFAULT_APPEARANCE,
  gotoAsset,
  installMocks,
  json,
  openAccountMenu,
  openFilters,
  settingsPages,
  ZOOM_NAME,
  filterSection
} from './helpers';
import {
  EVERYONE,
  PARTS_CATALOG,
  PEOPLE_FACES,
  PEOPLE_LOCKED,
  SAM3_PARTS_MODEL,
  SCENE_CATALOG,
  SEGFORMER_CATALOG
} from './sceneModels';
import { openTileLoupe, tapCentre } from './touch';
import { openMasks, sheet } from './touchMasks';

const IMPACTS = new Set(['serious', 'critical']);

async function audit(page: Page, scope?: string): Promise<string[]> {
  const results = await settledAxe(page, scope);
  return results.violations
    .filter((v) => IMPACTS.has(v.impact ?? ''))
    .map(
      (v) =>
        `${v.id}: ${v.nodes.map((n) => `${n.target.join(' ')} (${n.failureSummary})`).join(', ')}`
    );
}

async function expectLightSurface(page: Page): Promise<void> {
  await expect(page.locator('html')).toHaveClass(/\blight\b/);
  await expect(page.getByRole('link').first()).toBeVisible();
  expect(await audit(page)).toEqual([]);
}

test('the photo grid has no serious accessibility violations', async ({ page }) => {
  await installMocks(page);
  await page.goto('/photos');
  await expect(page.getByRole('link').first()).toBeVisible();

  expect(await audit(page)).toEqual([]);
});

test('the default light theme has no serious accessibility violations on any surface', async ({
  page
}) => {
  test.setTimeout(60_000);
  await installMocks(page, {
    appearance: { ...DEFAULT_APPEARANCE, mode: 'light', light_theme: 'immich-edit-light' }
  });
  await page.goto('/settings/preferences#appearance');
  await expectLightSurface(page);

  for (const [name, path] of [
    ['Account', '/settings/account'],
    [/^Administration/, '/settings/administration']
  ] as const) {
    await settingsPages(page).getByRole('link', { name }).click();
    await expect(page).toHaveURL(path);
    await expect(page.locator('html')).not.toHaveAttribute('data-page-motion');
    await expectLightSurface(page);
  }

  await page.goto('/photos');
  await expectLightSurface(page);
});

for (const theme of ['catppuccin-latte', 'one-light', 'everforest-light'] as const) {
  test(`the appearance settings and photos have no serious accessibility violations in ${theme}`, async ({
    page
  }) => {
    await installMocks(page, {
      appearance: { ...DEFAULT_APPEARANCE, mode: 'light', light_theme: theme }
    });
    await page.goto('/settings/preferences#appearance');
    await expectLightSurface(page);

    await page.goto('/photos');
    await expectLightSurface(page);
  });
}

test('open browse filters have no serious accessibility violations', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await installMocks(page);
  await page.goto('/photos');

  await openFilters(page, 'Date', 'File', 'Camera', 'Place');
  await expect(filterSection(page, 'Place')).toHaveAttribute('aria-expanded', 'true');
  expect(await audit(page)).toEqual([]);
});

test('saved views and the save form have no serious accessibility violations', async ({ page }) => {
  await installMocks(page, {
    savedViews: [
      {
        id: 'view-1',
        name: 'Favorites',
        url: '/photos?favorite=1',
        created_at: '2026-01-01T00:00:00Z',
        updated_at: '2026-01-01T00:00:00Z'
      }
    ]
  });
  await page.goto('/photos?favorite=1');

  const panel = await openFilters(page);
  await panel.getByRole('button', { name: 'Save view', exact: true }).click();
  await expect(panel.getByRole('textbox', { name: 'View name' })).toBeFocused();
  const saved = page.getByRole('list', { name: 'Saved views' }).getByRole('link');
  await expect(saved).toHaveAttribute('aria-current', 'page');
  await expect(saved).not.toHaveAttribute('tabindex');
  await expect(saved).not.toHaveAttribute('type');
  expect(await audit(page)).toEqual([]);
});

test('the loupe and mobile action menu have no serious accessibility violations', async ({
  page
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await installMocks(page);
  await page.goto('/photos');
  await expect(page.locator(`[role="group"] > a[href^="/assets/${ASSET_ID}?"]`)).toBeVisible();

  await openTileLoupe(page, page.locator('[role="group"][data-name]').first());
  await page.getByRole('button', { name: 'More loupe actions' }).click();
  await expect(page.getByRole('button', { name: /^Clipping overlay/ })).toBeVisible();

  expect(await audit(page)).toEqual([]);
});

test('the editor has no serious accessibility violations', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  expect(await audit(page)).toEqual([]);
});

const PEOPLE_CATALOG = {
  ...SCENE_CATALOG,
  models: [...SCENE_CATALOG.models, { id: 'depth', kind: 'depth', installed: false }]
};

async function openMaskPicker(page: Page, catalog: object): Promise<void> {
  await installMocks(page, { faces: PEOPLE_FACES });
  await page.route('**/api/masks/models', (route) => route.fulfill(json(catalog)));
  await gotoAsset(page);
  await page.getByRole('tab', { name: 'Masks' }).click();
  await page.getByRole('button', { name: 'New mask' }).click();
}

test('the open People flyout names every row by its visible text', async ({ page }) => {
  await openMaskPicker(page, PEOPLE_CATALOG);
  await glideTo(page, page.getByRole('button', { name: 'People', exact: true }), 0.3);
  await expect(page.getByRole('button', { name: EVERYONE, exact: true })).toBeVisible();

  expect(await audit(page)).toEqual([]);
  expect(await nameMismatches(page)).toEqual([]);
});

test('the open parts flyout names every row by its visible text', async ({ page }) => {
  await openMaskPicker(page, PARTS_CATALOG);
  const people = page.getByRole('button', { name: 'People', exact: true });
  await glideTo(page, people, 0.3);
  const hanne = page.getByRole('button', { name: 'Hanne Kristiansen', exact: true });
  await slideTo(page, people, hanne);
  await expect(page.getByRole('button', { name: 'Whole person', exact: true })).toBeVisible();

  expect(await audit(page)).toEqual([]);
  expect(await nameMismatches(page)).toEqual([]);
});

test('a locked People row names its reason', async ({ page }) => {
  await openMaskPicker(page, SEGFORMER_CATALOG);
  await expect(page.getByRole('button', { name: PEOPLE_LOCKED, exact: true })).toBeVisible();

  expect(await nameMismatches(page)).toEqual([]);
});

test(
  'the touch People page names every row by its visible text',
  { tag: ['@touch', '@phone'] },
  async ({ page }) => {
    await openMasks(page, { faces: PEOPLE_FACES }, PEOPLE_CATALOG);
    await page.getByRole('button', { name: 'All tools' }).tap();
    const dialog = sheet(page);
    await expect(dialog.getByRole('button', { name: /^Depth/ })).toBeVisible();
    expect(await nameMismatches(page, '[role="dialog"]')).toEqual([]);

    await tapCentre(page, dialog.getByRole('button', { name: 'People', exact: true }));
    await expect(dialog.getByRole('button', { name: EVERYONE, exact: true })).toBeVisible();
    expect(await nameMismatches(page, '[role="dialog"]')).toEqual([]);
    expect(await audit(page, '[role="dialog"]')).toEqual([]);
  }
);

test(
  'the touch parts page names every row by its visible text',
  { tag: ['@touch', '@phone'] },
  async ({ page }) => {
    await openMasks(page, { faces: PEOPLE_FACES }, PARTS_CATALOG);
    await page.getByRole('button', { name: 'All tools' }).tap();
    const dialog = sheet(page);
    await tapCentre(page, dialog.getByRole('button', { name: 'People', exact: true }));
    await tapCentre(page, dialog.getByRole('button', { name: 'Hanne Kristiansen', exact: true }));
    await expect(dialog.getByRole('button', { name: 'Back to Hanne Kristiansen' })).toBeFocused();

    expect(await nameMismatches(page, '[role="dialog"]')).toEqual([]);
    expect(await audit(page, '[role="dialog"]')).toEqual([]);
  }
);

async function openLicence(page: Page): Promise<void> {
  await installMocks(page);
  await page.route('**/api/masks/models', (route) =>
    route.fulfill(json({ ...PARTS_CATALOG, models: [SAM3_PARTS_MODEL], active: {} }))
  );
  await page.goto('/settings/administration#models');
  await page.getByRole('button', { name: 'Download SAM 3', exact: true }).click();
  await expect(page.getByRole('dialog', { name: 'Download SAM 3?' })).toBeVisible();
}

test('the model licence dialog has no serious accessibility violations', async ({ page }) => {
  await openLicence(page);

  expect(await audit(page, '[role="dialog"]')).toEqual([]);
  expect(await nameMismatches(page, '[role="dialog"]')).toEqual([]);
});

test(
  'the touch model licence sheet has no serious accessibility violations',
  { tag: ['@touch', '@phone'] },
  async ({ page }) => {
    await openLicence(page);

    expect(await audit(page, '[role="dialog"]')).toEqual([]);
    expect(await nameMismatches(page, '[role="dialog"]')).toEqual([]);
  }
);

test(
  'the touch tools name a locked People cell by its reason',
  { tag: ['@touch', '@phone'] },
  async ({ page }) => {
    await openMasks(page, { faces: PEOPLE_FACES }, SEGFORMER_CATALOG);
    await page.getByRole('button', { name: 'All tools' }).tap();
    await expect(
      sheet(page).getByRole('button', { name: PEOPLE_LOCKED, exact: true })
    ).toBeVisible();

    expect(await nameMismatches(page, '[role="dialog"]')).toEqual([]);
  }
);

test('the hue wheel reports hue and saturation together', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Color Grading', exact: true }).click();
  const wheel = page.getByRole('slider', { name: 'Hue and saturation wheel' }).first();
  await expect(wheel).toHaveAttribute('aria-valuetext', 'hue 0°, saturation 0%');

  await wheel.focus();
  await wheel.press('ArrowRight');
  await wheel.press('ArrowUp');
  await expect(wheel).toHaveAttribute('aria-valuetext', 'hue 1°, saturation 1%');

  expect(await audit(page)).toEqual([]);
});

test('open shared overlays stay accessible and inside the viewport', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await installMocks(page);
  await page.goto('/photos');

  const menu = await openAccountMenu(page);
  expect(await audit(page)).toEqual([]);
  await menu.getByRole('button', { name: 'Keyboard shortcuts' }).click();
  const dialog = page.getByRole('dialog', { name: 'Keyboard shortcuts' });
  await expect(dialog).toBeVisible();
  expect(await audit(page)).toEqual([]);

  const dialogBox = await dialog.boundingBox();
  expect(dialogBox).not.toBeNull();
  expect(dialogBox!.x).toBeGreaterThanOrEqual(0);
  expect(dialogBox!.y).toBeGreaterThanOrEqual(0);
  expect(dialogBox!.x + dialogBox!.width).toBeLessThanOrEqual(1024);
  expect(dialogBox!.y + dialogBox!.height).toBeLessThanOrEqual(768);

  await page.keyboard.press('Escape');
  await gotoAsset(page);
  await page.getByRole('button', { name: ZOOM_NAME }).click();

  const popover = page.getByRole('button', { name: 'Zoom In' }).locator('..');
  await expect(popover).toBeVisible();
  expect(await audit(page)).toEqual([]);

  const popoverBox = await popover.boundingBox();
  expect(popoverBox).not.toBeNull();
  expect(popoverBox!.x).toBeGreaterThanOrEqual(0);
  expect(popoverBox!.y).toBeGreaterThanOrEqual(0);
  expect(popoverBox!.x + popoverBox!.width).toBeLessThanOrEqual(1024);
  expect(popoverBox!.y + popoverBox!.height).toBeLessThanOrEqual(768);
});

test('visible feedback has accessible live-region semantics', async ({ page }) => {
  await installMocks(page, { smartFails: true });
  await page.goto('/search?q=red%20car');

  const message = 'Smart search unavailable, showing filename matches';
  const toast = page.getByRole('status').filter({ hasText: message });
  await expect(toast).toBeVisible();
  await expect(toast).toHaveAttribute('aria-live', 'polite');
  await expect(toast).toHaveCSS('opacity', '1');
  expect(await audit(page)).toEqual([]);
});

test('the login page has no serious accessibility violations', async ({ page }) => {
  await page.route('**/api/**', (route) => {
    const p = new URL(route.request().url()).pathname;
    if (p === '/api/setup/status')
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ configured: true })
      });
    if (p === '/api/auth/me')
      return route.fulfill({
        status: 401,
        contentType: 'application/json',
        body: JSON.stringify({ code: 'unauthorized', message: 'unauthorized' })
      });
    return route.fulfill({ status: 200, contentType: 'application/json', body: '{}' });
  });

  await page.goto('/login');
  await expect(page.getByLabel('Immich email', { exact: true })).toBeVisible();

  expect(await audit(page)).toEqual([]);
});
