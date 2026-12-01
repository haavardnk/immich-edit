import { expect, test, type Page } from '@playwright/test';
import { installMocks, json, mockAlbumSummary } from './helpers';

type Stop = { path: string; text: string };

const PHOTOS: Stop = { path: '/photos', text: 'Photos' };
const LIBRARY: Stop = { path: '/library', text: 'Collections' };

const SHELL_STOPS: Stop[] = [
  { path: '/albums', text: 'No albums' },
  { path: '/search', text: 'Search your library' },
  LIBRARY
];

const COLLECTION_STOPS: Stop[] = [
  { path: '/favorites', text: 'Favorites' },
  { path: '/edited', text: 'Edited' },
  { path: '/folders', text: 'Select a folder' },
  { path: '/people', text: 'No people' },
  { path: '/tags', text: 'No tags' }
];

const ENTITY_STOPS: Stop[] = [
  { path: '/albums/album-1', text: 'Review album' },
  { path: '/people/person-1', text: 'Person' },
  { path: '/tags/tag-1', text: 'Tag' }
];

async function installRouteMocks(page: Page): Promise<void> {
  await installMocks(page);
  await page.route('**/api/albums/album-1', (route) =>
    route.fulfill(
      json(
        mockAlbumSummary({
          id: 'album-1',
          albumName: 'Review album',
          assetIds: ['a'],
          updatedAt: '2024-01-01T00:00:00Z'
        })
      )
    )
  );
}

async function expectFits(page: Page, stop: Stop): Promise<void> {
  await expect(page).toHaveURL((url) => url.pathname === stop.path);
  await expect(page.locator('html')).not.toHaveAttribute('data-page-motion');
  await expect(page.getByText(stop.text, { exact: true }).first()).toBeVisible();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 2)
  ).toBe(true);
}

for (const size of [
  { width: 1600, height: 832, linked: ['/albums'] },
  { width: 390, height: 844, linked: ['/albums', '/search', '/library'] }
]) {
  test(`browse routes fit ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize({ width: size.width, height: size.height });
    await installRouteMocks(page);

    await page.goto(PHOTOS.path);
    await expectFits(page, PHOTOS);

    for (const stop of SHELL_STOPS) {
      if (size.linked.includes(stop.path)) {
        await page.locator(`a[href="${stop.path}"]`).filter({ visible: true }).first().click();
      } else {
        await page.goto(stop.path);
      }
      await expectFits(page, stop);
    }

    const collections = page.getByRole('main').getByRole('list', { name: 'Collections' });
    for (const stop of COLLECTION_STOPS) {
      await collections.locator(`a[href="${stop.path}"]`).click();
      await expectFits(page, stop);
      await page.goBack();
      await expectFits(page, LIBRARY);
    }

    for (const stop of ENTITY_STOPS) {
      await page.goto(stop.path);
      await expectFits(page, stop);
    }
  });
}
