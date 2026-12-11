import { expect, test, type Locator, type Page } from '@playwright/test';
import {
  ASSET_DETAIL,
  ASSET_ID,
  ASSET_SUMMARY,
  gotoAsset,
  installMocks,
  json,
  ACCOUNT_NAME,
  ZOOM_NAME
} from './helpers';
import { SOURCE_MOCKS } from './previewSource';

const TAGS = [
  { id: 'tag-1', value: 'Landscape' },
  { id: 'tag-2', value: 'Portrait' }
];

const PAST_POINTER_FOCUS_MS = 300;

const NEXT_ASSET = {
  ...ASSET_SUMMARY,
  id: '00000000-0000-0000-0000-000000000002',
  originalFileName: 'IMG_0002.ARW'
};

test('the shortcuts dialog opens from the keyboard and returns focus on close', async ({
  page
}) => {
  await installMocks(page);
  await page.goto('/photos');

  const trigger = page
    .getByRole('navigation', { name: 'Global navigation' })
    .getByRole('button', { name: ACCOUNT_NAME });
  await trigger.focus();
  await page.keyboard.press('Enter');
  await expect
    .poll(() =>
      page.evaluate(() => document.activeElement?.closest('[data-popover-content]') !== null)
    )
    .toBe(true);
  const row = page.locator('[data-popover-content]').getByRole('button', {
    name: 'Keyboard shortcuts'
  });
  await row.focus();
  await expect(row).toBeFocused();
  await page.keyboard.press('Enter');

  const filter = page.getByRole('textbox', { name: 'Filter shortcuts' });
  await expect(filter).toBeFocused();

  await page.keyboard.press('Escape');
  await expect(filter).toBeHidden();
  await expect(trigger).toBeFocused();
});

test('a popover closes on Escape and restores focus to its trigger', async ({ page }) => {
  await installMocks(page);
  await page.route('**/api/tags', (route) => route.fulfill(json(TAGS)));
  await gotoAsset(page);

  const trigger = page.getByRole('button', { name: 'Tags (Shift+T)' });
  await trigger.focus();
  await page.keyboard.press('Enter');

  const search = page.getByRole('textbox', { name: 'Add tags…' });
  await expect(search).toBeFocused();

  await page.keyboard.press('Escape');
  await expect(search).toBeHidden();
  await expect(trigger).toBeFocused();
});

test('the sidebar section trigger toggles with the keyboard', async ({ page }) => {
  await installMocks(page);
  await page.goto('/photos');

  const albums = page.getByRole('button', { name: /^(Show|Hide) albums$/ });
  await albums.focus();
  await expect(albums).toHaveAttribute('aria-expanded', 'false');

  await page.keyboard.press('Enter');
  await expect(albums).toHaveAttribute('aria-expanded', 'true');

  await page.keyboard.press('Enter');
  await expect(albums).toHaveAttribute('aria-expanded', 'false');
});

test('the rating radiogroup keeps its arrow keys from the editor keymap', async ({ page }) => {
  await installMocks(page, { assets: [ASSET_SUMMARY, NEXT_ASSET] });
  await page.addInitScript(() => {
    localStorage.setItem('immich-edit:settings', JSON.stringify({ metadataPushConsented: true }));
  });
  await page.route('**/api/assets/*', async (route) => {
    if (route.request().method() !== 'PUT') return route.fallback();
    const body = route.request().postDataJSON() as { rating?: number | null };
    return route.fulfill(json({ ...ASSET_DETAIL, exifInfo: { rating: body.rating ?? null } }));
  });

  await page.goto('/photos');
  const link = page
    .locator(`[role="group"] a[aria-label="Edit"][href^="/assets/${ASSET_ID}?"]`)
    .first();
  await link.evaluate((el) => (el as HTMLAnchorElement).click());
  await expect(page).toHaveURL(new RegExp(`/assets/${ASSET_ID}(?:\\?.*)?$`));

  const group = page.getByRole('radiogroup', { name: 'Rating' });
  await group.focus();
  await expect(group).toBeFocused();

  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('radio', { name: '1 star', exact: true })).toHaveAttribute(
    'aria-checked',
    'true'
  );

  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('radio', { name: '2 stars', exact: true })).toHaveAttribute(
    'aria-checked',
    'true'
  );

  await page.keyboard.press('ArrowLeft');
  await expect(page.getByRole('radio', { name: '1 star', exact: true })).toHaveAttribute(
    'aria-checked',
    'true'
  );

  for (const star of ['1 star', '2 stars', '3 stars', '4 stars', '5 stars'])
    await expect(page.getByRole('radio', { name: star, exact: true })).toHaveAttribute(
      'tabindex',
      '-1'
    );

  await expect(page).toHaveURL(new RegExp(`/assets/${ASSET_ID}(?:\\?.*)?$`));
});

test('menu rows step with the arrow keys and Tab stays in the menu', async ({ page }) => {
  await installMocks(page);
  await gotoAsset(page);
  await page.getByRole('tab', { name: 'Masks' }).press('Enter');
  const trigger = page.getByRole('button', { name: 'New mask' });
  await trigger.focus();
  await page.keyboard.press('Enter');
  const menu = page.locator('[data-popover-content]');
  const row = (name: string) => menu.getByRole('button', { name, exact: true });
  await expect(row('Linear gradient')).toBeFocused();

  await page.keyboard.press('ArrowDown');
  await expect(row('Radial gradient')).toBeFocused();
  await page.keyboard.press('End');
  await expect(row('Color range')).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(row('Linear gradient')).toBeFocused();
  await page.keyboard.press('ArrowUp');
  await expect(row('Color range')).toBeFocused();
  await page.keyboard.press('Home');
  await expect(row('Linear gradient')).toBeFocused();

  await page.keyboard.press('Tab');
  await expect(row('Radial gradient')).toBeFocused();
  await expect(page.getByRole('tabpanel', { name: 'Masks' })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(menu).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Radial center' })).toBeVisible();
});

async function gotoZoomable(page: Page): Promise<Locator> {
  await installMocks(page, SOURCE_MOCKS);
  await gotoAsset(page);
  await expect(page.getByTestId('view-render')).toBeVisible();
  return page.getByRole('button', { name: ZOOM_NAME });
}

for (const close of ['Escape', 'an outside click', 'a trigger click'] as const) {
  test(`Space zooms after a menu opened with the mouse closes on ${close}`, async ({ page }) => {
    const zoom = await gotoZoomable(page);
    const more = page.getByRole('button', { name: 'More editor actions' });
    const clip = page.getByRole('button', { name: 'Clipping overlay' });

    await more.click();
    await expect(clip).toBeVisible();
    await page.waitForTimeout(PAST_POINTER_FOCUS_MS);
    if (close === 'Escape') await page.keyboard.press('Escape');
    else if (close === 'a trigger click') await more.click();
    else await page.getByTestId('preview-image').click({ position: { x: 5, y: 5 } });
    await expect(clip).toBeHidden();

    await page.keyboard.press('Space');
    await expect(zoom).toHaveText('100%');
    await expect(clip).toBeHidden();
  });
}

test('Space zooms after a section header is clicked with the mouse', async ({ page }) => {
  const zoom = await gotoZoomable(page);
  const detail = page.locator('[data-collapsible-trigger]', { hasText: /^\s*Detail\s*$/ });

  await detail.click();
  await expect(detail).toHaveAttribute('aria-expanded', 'true');

  await page.keyboard.press('Space');
  await expect(zoom).toHaveText('100%');
  await expect(detail).toHaveAttribute('aria-expanded', 'true');
});

test('a keyboard-focused trigger still takes Space', async ({ page }) => {
  const zoom = await gotoZoomable(page);
  const more = page.getByRole('button', { name: 'More editor actions' });
  const clip = page.getByRole('button', { name: 'Clipping overlay' });
  const detail = page.locator('[data-collapsible-trigger]', { hasText: /^\s*Detail\s*$/ });

  await more.focus();
  await page.keyboard.press('Space');
  await expect(clip).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(clip).toBeHidden();
  await expect(more).toBeFocused();
  await page.waitForTimeout(PAST_POINTER_FOCUS_MS);
  await page.keyboard.press('Space');
  await expect(clip).toBeVisible();
  await page.keyboard.press('Escape');

  await detail.focus();
  const expanded = await detail.getAttribute('aria-expanded');
  await page.keyboard.press('Space');
  await expect(detail).not.toHaveAttribute('aria-expanded', expanded ?? '');
  await expect(zoom).toHaveText('Fit');
});
