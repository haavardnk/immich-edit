import { expect, test, type Locator, type Page } from '@playwright/test';
import { openBrowse } from './browse';

function root(page: Page): Locator {
  return page.locator('html');
}

test('a desktop browser gets the desktop layout', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await openBrowse(page);

  await expect(root(page)).toHaveAttribute('data-layout', 'desktop');
  await expect(root(page)).not.toHaveAttribute('data-wide');
});
