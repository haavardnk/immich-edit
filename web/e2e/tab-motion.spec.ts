import { expect, test, type Locator, type Page } from '@playwright/test';
import { installMocks } from './helpers';
import { open, tab } from './touchShell';

const SLIDE_NEXT = ['new page-in-end', 'old page-slide-out-start'];
const SLIDE_PREVIOUS = ['new page-slide-in-start', 'old page-out-end'];
const FADE = ['new page-through-in', 'old page-fade-out'];

async function recordPageGroup(page: Page): Promise<() => Promise<string[]>> {
  await page.evaluate(() => {
    const seen: string[] = [];
    Reflect.set(window, '__pageGroup', seen);
    const sample = (): void => {
      for (const animation of document.getAnimations()) {
        const pseudo = (animation.effect as KeyframeEffect | null)?.pseudoElement ?? '';
        const side = /^::view-transition-(old|new)\(page\)$/.exec(pseudo)?.[1];
        if (!side) continue;
        const entry = `${side} ${(animation as CSSAnimation).animationName}`;
        if (!seen.includes(entry)) seen.push(entry);
      }
      requestAnimationFrame(sample);
    };
    requestAnimationFrame(sample);
  });
  return () =>
    page.evaluate(() => {
      const seen = Reflect.get(window, '__pageGroup') as string[];
      return seen.splice(0).sort();
    });
}

async function go(page: Page, link: Locator, to: string): Promise<void> {
  await link.tap();
  await expect(page).toHaveURL(to);
  await expect(page.locator('html')).not.toHaveAttribute('data-page-motion');
}

async function expectTabSlides(page: Page): Promise<void> {
  await open(page, '/albums');
  const take = await recordPageGroup(page);

  await go(page, tab(page, 'Search'), '/search');
  expect(await take()).toEqual(SLIDE_NEXT);

  await go(page, tab(page, 'Photos'), '/photos');
  expect(await take()).toEqual(SLIDE_PREVIOUS);

  await go(page, tab(page, 'Library'), '/library');
  expect(await take()).toEqual(SLIDE_NEXT);
}

test.describe('tab motion on a phone', { tag: ['@touch', '@phone'] }, () => {
  test('tabs slide in tab order in portrait', async ({ page }) => {
    await expectTabSlides(page);
  });

  test('tabs slide in tab order in landscape', async ({ page }) => {
    await page.setViewportSize({ width: 915, height: 412 });
    await expectTabSlides(page);
  });
});

test.describe('tab motion on a tablet', { tag: ['@touch', '@tablet'] }, () => {
  test('tabs slide in tab order in portrait', async ({ page }) => {
    await page.setViewportSize({ width: 820, height: 1180 });
    await expectTabSlides(page);
  });

  test('sidebar roots fade in landscape', async ({ page }) => {
    await installMocks(page);
    await page.goto('/photos');
    const take = await recordPageGroup(page);
    const sidebar = page.locator('[data-wide-sidebar]');

    await go(page, sidebar.getByRole('link', { name: /^Albums/ }), '/albums');
    expect(await take()).toEqual(FADE);
  });
});

test('sidebar roots fade on desktop', async ({ page }) => {
  await installMocks(page);
  await page.goto('/photos');
  const take = await recordPageGroup(page);
  const sidebar = page.getByRole('complementary', { name: 'Library' });

  await sidebar.getByRole('link', { name: /^Albums/ }).click();
  await expect(page).toHaveURL('/albums');
  await expect(page.locator('html')).not.toHaveAttribute('data-page-motion');
  expect(await take()).toEqual(FADE);
});
