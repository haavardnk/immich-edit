import { expect, test, type Locator, type Page } from '@playwright/test';
import { settleAnimations } from './animations';
import { cullBar, loupeToolbar, tile } from './browse';
import { numberedAssets } from './helpers';
import { openTileLoupe } from './touch';
import { appBar, drawer, open, openDrawer, tab } from './touchShell';

type TopEdge = { position: string; top: number; background: string | null; colours: number };

const ASSETS = numberedAssets(3);

function topEdge(page: Page): Promise<TopEdge | null> {
  return page.evaluate(() => {
    const visible = (colour: string) =>
      colour !== 'transparent' && !/rgba\(.*,\s*0\)$/.test(colour) && !/\/\s*0\)$/.test(colour);
    const unblock = document.createElement('style');
    unblock.textContent = '* { pointer-events: auto !important; }';
    document.head.append(unblock);
    const hit = document.elementFromPoint(window.innerWidth / 2, 4);
    unblock.remove();
    const backgrounds: string[] = [];
    for (let element = hit; element; element = element.parentElement) {
      const rect = element.getBoundingClientRect();
      const style = getComputedStyle(element);
      const sized = rect.width >= window.innerWidth * 0.9 && rect.height > 10;
      if (sized && visible(style.backgroundColor)) backgrounds.push(style.backgroundColor);
      if (sized && (style.position === 'fixed' || style.position === 'sticky')) {
        return {
          position: style.position,
          top: rect.top,
          background: backgrounds[0] ?? null,
          colours: new Set(backgrounds).size
        };
      }
    }
    return null;
  });
}

function background(target: Locator): Promise<string> {
  return target.evaluate((element) => getComputedStyle(element).backgroundColor);
}

test.describe(
  'the top edge gives iOS an opaque bar to tint the status bar with',
  { tag: ['@touch', '@phone'] },
  () => {
    test(
      'the app bar on Photos, Search and Settings is a sticky page-coloured surface',
      { tag: '@touch-smoke' },
      async ({ page }) => {
        const expectStickyAppBar = async (path: string, title: string): Promise<void> => {
          await expect(page).toHaveURL(path);
          await expect(appBar(page).getByRole('heading', { level: 1 })).toHaveText(title);
          await expect(page.locator('html')).not.toHaveAttribute('data-page-motion');
          await settleAnimations(page);
          const bar = appBar(page);
          await expect(bar).toBeVisible();
          const colour = await background(bar);
          await expect
            .poll(() => topEdge(page))
            .toEqual({ position: 'sticky', top: 0, background: colour, colours: 1 });
        };

        await test.step('/photos', async () => {
          await open(page, '/photos', { assets: ASSETS });
          await expectStickyAppBar('/photos', 'Photos');
        });

        await test.step('/search', async () => {
          await tab(page, 'Search').tap();
          await expectStickyAppBar('/search', 'Search');
        });

        await test.step('/settings', async () => {
          const panel = await openDrawer(page);
          await panel.getByRole('button', { name: 'Settings', exact: true }).tap();
          await expect(drawer(page)).toBeHidden();
          await expectStickyAppBar('/settings', 'Settings');
        });
      }
    );

    test('the loupe bars keep the app chrome colour and the editor toolbar backs the top edge', async ({
      page
    }) => {
      await open(page, '/photos', { assets: ASSETS });

      await test.step('loupe', async () => {
        const chrome = await background(page.locator('[data-app-bar]'));
        await openTileLoupe(page, tile(page, 'IMG_0002.ARW'));
        const toolbar = loupeToolbar(page);
        await expect(toolbar.getByRole('heading')).toHaveText('IMG_0002.ARW');

        expect(await background(cullBar(page))).toBe(chrome);
        expect(await background(toolbar)).toBe(chrome);
        await expect
          .poll(() => topEdge(page))
          .toEqual({ position: 'fixed', top: 0, background: chrome, colours: 1 });
      });

      await test.step('editor', async () => {
        await cullBar(page).getByRole('button', { name: 'Edit', exact: true }).tap();
        await expect(page).toHaveURL(new RegExp(`/assets/${ASSETS[1]!.id}\\?from=`));
        await expect(loupeToolbar(page)).toHaveCount(0);
        const toolbar = page.getByRole('navigation', { name: 'Editor toolbar' });
        await expect(toolbar).toBeVisible();
        await settleAnimations(page);
        const colour = await background(toolbar);
        await expect
          .poll(() => topEdge(page))
          .toEqual({ position: 'sticky', top: 0, background: colour, colours: 1 });
      });
    });
  }
);
