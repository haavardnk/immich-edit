import { expect, test, type Page } from '@playwright/test';
import { installMocks } from './helpers';
import { BERGEN, GEILO, PLACED, PLACED_MARKERS, markers } from './mapFixtures';
import { PlacesMock, savedPlace } from './placesMocks';

const HYTTA = savedPlace('place-hytta', 'Hytta', {
  lat: 60.6289,
  lon: 6.4153,
  city: 'Voss',
  state: 'Vestland',
  country: 'Norway'
});

const FINSE = { name: 'Finse', detail: 'Ulvik, Vestland, Norway', lat: 60.6019, lon: 7.5042 };
const TOKYO = { name: 'Tokyo', detail: 'Japan', lat: 35.6762, lon: 139.6503 };

async function openSearchMap(page: Page, places = new PlacesMock()): Promise<PlacesMock> {
  await installMocks(page, {
    assets: PLACED,
    mapMarkers: PLACED_MARKERS,
    places,
    placeName: BERGEN,
    mapSearch: true,
    mapPlaces: [GEILO, FINSE, TOKYO],
    metadataPushConsented: true
  });
  await page.goto('/map');
  await expect(markers(page)).toHaveCount(2);
  return places;
}

function bar(page: Page) {
  return page.getByRole('group', { name: 'Map view' });
}

function field(page: Page) {
  return bar(page).getByRole('textbox', { name: 'Search places' });
}

function results(page: Page) {
  return page.locator('[data-map-view-bar] ~ div');
}

function pin(page: Page) {
  return page.locator('[data-found-pin]');
}

async function widthSamples(page: Page): Promise<number[]> {
  return page.evaluate(
    () =>
      new Promise<number[]>((resolve) => {
        const segment = document.querySelector('[data-map-search]');
        const widths: number[] = [];
        const started = performance.now();
        const sample = (): void => {
          widths.push(Math.round(segment?.getBoundingClientRect().width ?? 0));
          if (performance.now() - started < 500) requestAnimationFrame(sample);
          else resolve(widths);
        };
        segment?.querySelector('button')?.click();
        requestAnimationFrame(sample);
      })
  );
}

test('the view bar search grows into a field, finds a spot and saves it', async ({ page }) => {
  const places = await openSearchMap(page);
  const open = bar(page).getByRole('button', { name: 'Search places' });
  await expect(open).not.toHaveAttribute('title');
  await open.hover();
  await expect(page.locator('[data-tooltip-content]')).toContainText('/');
  await page.mouse.move(0, 0);

  const widths = await widthSamples(page);
  expect(new Set(widths.filter((width) => width > 40 && width < 290)).size).toBeGreaterThan(2);
  expect(widths.at(-1)).toBe(300);
  await expect(field(page)).toBeFocused();
  await expect(bar(page).getByRole('button', { name: 'Fit all photos' })).toBeVisible();

  await field(page).fill('gei');
  const list = results(page);
  await expect(list.getByRole('button', { name: /Geilo/ })).toBeVisible();
  await expect(list).toContainText('Search by Photon · OpenStreetMap');
  await field(page).press('ArrowDown');
  await expect(list.getByRole('button', { name: /Geilo/ })).toBeFocused();
  await page.keyboard.press('Enter');

  await expect(pin(page)).toHaveCount(1);
  const menu = page.getByRole('group', { name: 'Geilo' });
  await expect(menu).toBeVisible();
  await expect(field(page)).toHaveCount(0);
  await expect(bar(page).getByRole('button', { name: 'Search places' })).toBeVisible();
  await expect(page.getByRole('dialog').filter({ has: menu })).toContainText(GEILO.detail);
  await menu.getByRole('button', { name: 'Save place here' }).click();

  const card = page.getByRole('dialog', { name: 'New place' });
  await expect(card.getByRole('textbox', { name: 'Place name' })).toHaveValue('Geilo');
  await expect(pin(page)).toHaveCount(0);
  await card.getByRole('button', { name: 'Save', exact: true }).click();
  await expect.poll(() => places.saved.map((place) => place.name)).toEqual(['Geilo']);
  expect(places.saved[0]!.lat).toBeCloseTo(GEILO.lat, 3);
  expect(places.saved[0]!.lon).toBeCloseTo(GEILO.lon, 3);
});

test('Esc closes the list, then the field, without leaving fullscreen', async ({ page }) => {
  await openSearchMap(page);
  await bar(page).getByRole('button', { name: 'Fullscreen' }).click();
  await expect(page.locator('[data-map-fullscreen]')).toHaveCount(1);
  await page.keyboard.press('/');
  await expect(field(page)).toBeFocused();
  await expect(field(page)).toHaveValue('');
  await field(page).fill('fin');
  await expect(results(page).getByRole('button', { name: /Finse/ })).toBeVisible();

  await page.keyboard.press('Escape');
  await expect(results(page).getByRole('button', { name: /Finse/ })).toHaveCount(0);
  await expect(field(page)).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(field(page)).toHaveCount(0);
  await expect(bar(page).getByRole('button', { name: 'Search places' })).toBeFocused();
  await expect(page.locator('[data-map-fullscreen]')).toHaveCount(1);
});

test('the found pin outlives its menu until the next search', async ({ page }) => {
  await openSearchMap(page);
  const open = bar(page).getByRole('button', { name: 'Search places' });
  await open.click();
  await page.mouse.move(0, 0);
  await field(page).fill('fin');
  await expect(results(page).getByRole('button', { name: /Finse/ })).toBeVisible();
  await field(page).press('Enter');
  const menu = page.getByRole('group', { name: 'Finse' });
  await expect(menu).toBeVisible();
  await expect(field(page)).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(menu).toHaveCount(0);
  await expect(pin(page)).toHaveCount(1);

  await pin(page).click();
  await expect(menu).toBeVisible();
  await page.keyboard.press('Escape');
  await open.click();
  await expect(field(page)).toBeFocused();
  await expect(pin(page)).toHaveCount(0);
});

test('a saved place found by name opens its card', async ({ page }) => {
  await openSearchMap(page, new PlacesMock({ saved: [HYTTA] }));
  await bar(page).getByRole('button', { name: 'Search places' }).click();
  await field(page).fill('hyt');
  const row = results(page).getByRole('button', { name: /Hytta/ });
  await expect(results(page).getByRole('list', { name: 'Saved places' })).toBeVisible();
  await row.click();
  await expect(page.getByRole('dialog', { name: 'Hytta' })).toContainText('Voss, Vestland, Norway');
  await expect(pin(page)).toHaveCount(0);
  await expect(field(page)).toHaveCount(0);
});

async function pinTrail(page: Page, name: string): Promise<string[]> {
  return page.evaluate(
    (name) =>
      new Promise<string[]>((resolve) => {
        const rows = document.querySelectorAll<HTMLElement>('[data-place-results] button');
        const row = [...rows].find((button) => button.textContent?.includes(name));
        const trail: string[] = [];
        const started = performance.now();
        const sample = (): void => {
          const box = document.querySelector('[data-found-pin]')?.getBoundingClientRect();
          if (box) trail.push(`${Math.round(box.x)},${Math.round(box.y)}`);
          if (performance.now() - started < 600) requestAnimationFrame(sample);
          else resolve(trail);
        };
        row?.click();
        requestAnimationFrame(sample);
      }),
    name
  );
}

test('a far result flies to its spot instead of jumping', async ({ page }) => {
  await openSearchMap(page);
  await bar(page).getByRole('button', { name: 'Search places' }).click();
  await page.mouse.move(0, 0);
  await field(page).fill('tok');
  await expect(results(page).getByRole('button', { name: /Tokyo/ })).toBeVisible();

  const trail = await pinTrail(page, 'Tokyo');
  expect(new Set(trail).size).toBeGreaterThan(3);
  await expect(page.getByRole('group', { name: 'Tokyo' })).toBeVisible();
  await expect(field(page)).toHaveCount(0);
  await expect(page).toHaveURL(/at=35\.676\d*%2C139\.650/);
});

test('pasted coordinates go to the spot', async ({ page }) => {
  await openSearchMap(page);
  await bar(page).getByRole('button', { name: 'Search places' }).click();
  await field(page).fill('60.534, 8.206');
  await expect(results(page).getByRole('button', { name: /Go to/ })).toBeVisible();
  await field(page).press('Enter');
  await expect(pin(page)).toHaveCount(1);
  await expect(page.locator('[data-place-menu]')).toBeVisible();
});

test.describe('searching the touch map', { tag: '@touch' }, () => {
  test('a found spot is saved from its sheet', async ({ page }) => {
    const places = await openSearchMap(page);
    const viewport = page.viewportSize()!;
    const cover = viewport.height > viewport.width;
    await bar(page).getByRole('button', { name: 'Search places' }).tap();
    await expect(field(page)).toBeFocused();
    const fit = bar(page).getByRole('button', { name: 'Fit all photos' });
    if (cover) await expect(fit).toBeHidden();
    else await expect(fit).toBeVisible();

    await field(page).fill('gei');
    await results(page).getByRole('button', { name: /Geilo/ }).tap();
    await expect(pin(page)).toHaveCount(1);
    const sheet = page.getByRole('dialog').filter({ hasText: GEILO.detail });
    await expect(sheet).toBeVisible();
    await expect(field(page)).toHaveCount(0);
    await expect(fit).toBeVisible();
    await sheet.getByRole('button', { name: 'Save place here' }).tap();
    const form = page.getByRole('dialog', { name: 'New place' });
    await expect(form.getByRole('textbox', { name: 'Place name' })).toHaveValue('Geilo');
    await form.getByRole('button', { name: 'Save', exact: true }).tap();
    await expect.poll(() => places.saved.map((place) => place.name)).toEqual(['Geilo']);
    await expect(fit).toBeVisible();
  });

  test('only the search hides the photo pill', { tag: '@phone' }, async ({ page }) => {
    await openSearchMap(page);
    const pill = page.locator('[data-map-pill]');
    await bar(page).getByRole('button', { name: 'Saved places' }).tap();
    await expect(pill).toBeVisible();
    await bar(page).getByRole('button', { name: 'Search places' }).tap();
    await expect(field(page)).toBeFocused();
    await expect(pill).toBeHidden();
    await bar(page).getByRole('button', { name: 'Close search' }).tap();
    await expect(pill).toBeVisible();
  });

  test('the close button brings the view buttons back', { tag: '@phone' }, async ({ page }) => {
    await openSearchMap(page);
    await bar(page).getByRole('button', { name: 'Search places' }).tap();
    await field(page).fill('fin');
    await bar(page).getByRole('button', { name: 'Close search' }).tap();
    await expect(field(page)).toHaveCount(0);
    await expect(bar(page).getByRole('button', { name: 'Fit all photos' })).toBeVisible();
  });

  test('iPad portrait covers the bar with the field', { tag: '@tablet' }, async ({ page }) => {
    await page.setViewportSize({ width: 820, height: 1180 });
    await openSearchMap(page);
    await bar(page).getByRole('button', { name: 'Search places' }).tap();
    await expect(bar(page).getByRole('button', { name: 'Fit all photos' })).toBeHidden();
    const area = (await page.getByRole('region', { name: 'Map of your photos' }).boundingBox())!;
    await expect
      .poll(async () => (await field(page).boundingBox())?.width ?? 0)
      .toBeGreaterThan(area.width - 80);
  });
});
