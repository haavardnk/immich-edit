import { expect, test, type Locator, type Page } from '@playwright/test';
import { apiRequest, installMocks } from './helpers';
import type { MockAlbum } from './searchMocks';
import { longPressUntil } from './touch';

const ALBUMS: MockAlbum[] = [
  {
    id: 'album-norway',
    albumName: 'Norway 2026',
    assetIds: ['a', 'b'],
    updatedAt: '2026-11-01T00:00:00Z'
  },
  {
    id: 'album-lofoten',
    albumName: 'Lofoten winter',
    assetIds: ['a'],
    updatedAt: '2026-10-01T00:00:00Z'
  },
  {
    id: 'album-family',
    albumName: 'Family',
    assetIds: ['a'],
    shared: true,
    isPinned: true,
    updatedAt: '2026-09-01T00:00:00Z',
    members: [
      { userId: '00000000-0000-0000-0000-000000000001', name: 'Hanne', role: 'owner' },
      { userId: '00000000-0000-0000-0000-0000000000bb', name: 'Anne Berg', role: 'editor' }
    ]
  }
];

const VIEWING: MockAlbum = {
  id: 'album-club',
  albumName: 'Photo club',
  assetIds: ['a'],
  ownerId: '00000000-0000-0000-0000-0000000000cc',
  shared: true,
  updatedAt: '2026-08-01T00:00:00Z'
};

const SPARE: MockAlbum[] = Array.from({ length: 9 }, (_, index) => ({
  id: `album-spare-${index}`,
  albumName: `Roll ${index + 1}`,
  assetIds: ['a'],
  updatedAt: `2026-07-0${index + 1}T00:00:00Z`
}));

async function open(
  page: Page,
  path: string,
  { albumPin = true, albums = ALBUMS }: { albumPin?: boolean; albums?: MockAlbum[] } = {}
): Promise<void> {
  await installMocks(page, { albums, albumPin, metadataPushConsented: true });
  await page.goto(path);
}

function grid(page: Page): Locator {
  return page.getByRole('list', { name: 'Albums' });
}

function card(page: Page, name: string): Locator {
  return grid(page).getByRole('listitem').filter({ hasText: name });
}

function order(page: Page): Promise<string[]> {
  return grid(page)
    .locator(':scope > li')
    .evaluateAll((items) =>
      items.map(
        (item) =>
          (item.getAttribute('role') === 'heading'
            ? item.textContent
            : item.querySelector('[data-truncate]')?.textContent
          )?.trim() ?? ''
      )
    );
}

async function recordMoves(page: Page): Promise<() => Promise<number>> {
  await page.evaluate(() => {
    const moved = new Set<Animation>();
    Reflect.set(window, '__albumMoves', moved);
    const sample = (): void => {
      for (const animation of document.getAnimations()) {
        const target = (animation.effect as KeyframeEffect | null)?.target;
        if (target?.matches('[aria-label="Albums"] > li')) moved.add(animation);
      }
      requestAnimationFrame(sample);
    };
    requestAnimationFrame(sample);
  });
  return () => page.evaluate(() => (Reflect.get(window, '__albumMoves') as Set<Animation>).size);
}

async function recordPinnedFades(page: Page): Promise<() => Promise<number>> {
  await page.evaluate(() => {
    const faded = new Set<Animation>();
    Reflect.set(window, '__pinnedFades', faded);
    const sample = (): void => {
      for (const animation of document.getAnimations()) {
        const target = (animation.effect as KeyframeEffect | null)?.target;
        if (target?.textContent?.trim() === 'Pinned') faded.add(animation);
      }
      requestAnimationFrame(sample);
    };
    requestAnimationFrame(sample);
  });
  return () => page.evaluate(() => (Reflect.get(window, '__pinnedFades') as Set<Animation>).size);
}

test.describe('pinned albums on the desktop', () => {
  test('pinned albums lead the grid and the sidebar', async ({ page }) => {
    await open(page, '/albums');
    await expect
      .poll(() => order(page))
      .toEqual(['Pinned', 'Family', 'Albums', 'Norway 2026', 'Lofoten winter']);
    await expect(card(page, 'Family').getByRole('img', { name: 'Pinned' })).toBeVisible();

    const sidebar = page.getByRole('complementary', { name: 'Library' });
    await sidebar.getByRole('button', { name: 'Show albums' }).click();
    const first = sidebar.getByRole('link', { name: /Family/ });
    await expect(first.getByRole('img', { name: 'Pinned' })).toBeVisible();
    await expect(sidebar.getByRole('link', { name: /Family|Norway|Lofoten/ }).first()).toHaveText(
      /Family/
    );
  });

  test('pin to top moves the card into the pinned group with motion', async ({ page }) => {
    await open(page, '/albums');
    const lofoten = card(page, 'Lofoten winter');
    await lofoten.hover();
    await lofoten.getByRole('button', { name: 'Album actions' }).click();
    const menu = page.locator('[data-popover-content]');
    await expect(menu.getByRole('button')).toHaveText([
      'Open album',
      'Pin to top',
      'Rename',
      'Edit description',
      'Delete album'
    ]);
    const moves = await recordMoves(page);
    const request = apiRequest(page, 'PATCH', '/api/albums/album-lofoten');
    await menu.getByRole('button', { name: 'Pin to top' }).click();
    expect((await request).postDataJSON()).toEqual({ isPinned: true });

    await expect
      .poll(() => order(page))
      .toEqual(['Pinned', 'Lofoten winter', 'Family', 'Albums', 'Norway 2026']);
    expect(await moves()).toBeGreaterThan(0);
  });

  test('unpinning a shared album says it is for everyone', async ({ page }) => {
    await open(page, '/albums');
    await card(page, 'Family').getByRole('link').click({ button: 'right' });
    const unpin = page.getByRole('menu').getByRole('menuitem', { name: /Unpin/ });
    await expect(unpin).toContainText('For everyone in this album');
    const request = apiRequest(page, 'PATCH', '/api/albums/album-family');
    await unpin.click();
    expect((await request).postDataJSON()).toEqual({ isPinned: false });
    await expect(page.getByRole('heading', { name: 'Pinned', level: 2 })).toHaveCount(0);
    await expect.poll(() => order(page)).toEqual(['Norway 2026', 'Lofoten winter', 'Family']);
  });

  test('a refused pin puts the card back and says so', async ({ page }) => {
    await open(page, '/albums');
    await page.route('**/api/albums/album-norway', (route) =>
      route.request().method() === 'PATCH'
        ? route.fulfill({ status: 500, json: { error: 'Immich is down' } })
        : route.fallback()
    );
    await card(page, 'Norway 2026').getByRole('link').click({ button: 'right' });
    await page.getByRole('menu').getByRole('menuitem', { name: 'Pin to top' }).click();
    await expect(page.getByRole('alert').filter({ hasText: 'Pin album' })).toBeVisible();
    await expect
      .poll(() => order(page))
      .toEqual(['Pinned', 'Family', 'Albums', 'Norway 2026', 'Lofoten winter']);
    await expect(card(page, 'Norway 2026').getByRole('img', { name: 'Pinned' })).toHaveCount(0);
  });

  test('a viewer gets no pin and filtering drops the headings', async ({ page }) => {
    await open(page, '/albums', { albums: [...ALBUMS, VIEWING, ...SPARE] });
    await card(page, 'Photo club').getByRole('link').click({ button: 'right' });
    await expect(page.getByRole('menu').getByRole('menuitem')).toHaveText([
      'Open album',
      'Leave album'
    ]);
    await page.keyboard.press('Escape');

    await page.getByRole('textbox', { name: /Filter albums/ }).fill('n');
    await expect(page.getByRole('heading', { name: 'Pinned', level: 2 })).toHaveCount(0);
    await expect.poll(() => order(page)).toEqual(['Norway 2026', 'Lofoten winter']);
    await page.getByRole('textbox', { name: /Filter albums/ }).fill('');
    await expect(page.getByRole('heading', { name: 'Pinned', level: 2 })).toBeVisible();
  });

  test('Immich 3 shows no pins and offers none', async ({ page }) => {
    await open(page, '/albums', {
      albumPin: false,
      albums: ALBUMS.map((album) => ({ ...album, isPinned: false }))
    });
    await expect(page.getByRole('heading', { name: 'Pinned', level: 2 })).toHaveCount(0);
    await expect(grid(page).getByRole('img', { name: 'Pinned' })).toHaveCount(0);
    const norway = card(page, 'Norway 2026');
    await norway.hover();
    await norway.getByRole('button', { name: 'Album actions' }).click();
    await expect(page.locator('[data-popover-content]').getByRole('button')).toHaveText([
      'Open album',
      'Rename',
      'Edit description',
      'Delete album'
    ]);
  });
});

test.describe('pinned albums on a phone', { tag: ['@touch', '@phone'] }, () => {
  test('long-press pins an album and the album page says so', async ({ page }) => {
    await open(page, '/albums');
    const actions = page.getByRole('dialog', { name: 'Norway 2026' });
    await longPressUntil(page, card(page, 'Norway 2026').getByRole('link'), actions);
    const request = apiRequest(page, 'PATCH', '/api/albums/album-norway');
    await actions.getByRole('button', { name: 'Pin to top' }).tap();
    expect((await request).postDataJSON()).toEqual({ isPinned: true });
    await expect
      .poll(() => order(page))
      .toEqual(['Pinned', 'Norway 2026', 'Family', 'Albums', 'Lofoten winter']);

    await card(page, 'Norway 2026').getByRole('link').tap();
    await expect(page).toHaveURL('/albums/album-norway');
    await expect(page.getByText('Pinned', { exact: true })).toBeVisible();
  });
});

test.describe('pinned albums on a phone in landscape', { tag: ['@touch', '@phone'] }, () => {
  test('the sheet unpins a shared album', async ({ page }) => {
    await page.setViewportSize({ width: 852, height: 393 });
    await open(page, '/albums');
    await expect(page.getByRole('heading', { name: 'Pinned', level: 2 })).toBeVisible();
    const actions = page.getByRole('dialog', { name: 'Family' });
    await longPressUntil(page, card(page, 'Family').getByRole('link'), actions);
    const unpin = actions.getByRole('button', { name: /Unpin/ });
    await expect(unpin).toContainText('For everyone in this album');
    await unpin.tap();
    await expect(page.getByRole('heading', { name: 'Pinned', level: 2 })).toHaveCount(0);
  });
});

test.describe('pinned albums on a tablet', { tag: ['@touch', '@tablet'] }, () => {
  test('the album page menu unpins first in its sheet', async ({ page }) => {
    await open(page, '/albums/album-family');
    await page.locator('main header').getByRole('button', { name: 'Album actions' }).tap();
    const actions = page.getByRole('dialog', { name: 'Family' });
    const unpin = actions.getByRole('button', { name: /Unpin/ });
    await expect(unpin).toContainText('For everyone in this album');
    const fades = await recordPinnedFades(page);
    const request = apiRequest(page, 'PATCH', '/api/albums/album-family');
    await unpin.tap();
    expect((await request).postDataJSON()).toEqual({ isPinned: false });
    await expect(page.getByText('Pinned', { exact: true })).toHaveCount(0);
    await expect.poll(fades).toBeGreaterThan(0);
  });

  test('pinning an album with no other details reveals its meta line', async ({ page }) => {
    await open(page, '/albums/album-lofoten');
    await expect(page.getByRole('heading', { name: 'Lofoten winter', level: 1 })).toBeVisible();
    await expect(page.getByText('Pinned', { exact: true })).toHaveCount(0);
    const fades = await recordPinnedFades(page);
    await page.locator('main header').getByRole('button', { name: 'Album actions' }).tap();
    await page
      .getByRole('dialog', { name: 'Lofoten winter' })
      .getByRole('button', { name: 'Pin to top' })
      .tap();
    await expect(page.getByText('Pinned', { exact: true })).toBeVisible();
    await expect.poll(fades).toBeGreaterThan(0);
  });
});
