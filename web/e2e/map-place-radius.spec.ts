import { expect, test, type Locator, type Page } from '@playwright/test';
import { openPlacing } from './mapFixtures';
import { PlacesMock, savedPlace } from './placesMocks';
import { longPressUntil } from './touch';

const NEAR = savedPlace('place-near', 'Nær', {
  lat: 60.3948,
  lon: 5.324,
  city: 'Bergen',
  state: 'Vestland',
  country: 'Norway'
});

function star(page: Page) {
  return page.locator(`[data-map-place="${NEAR.id}"]`);
}

function ring(page: Page) {
  return page.locator('[data-place-circle] > span');
}

async function ringWidth(page: Page): Promise<number> {
  return ring(page).evaluate((element) => parseFloat(element.style.width));
}

async function ringAtZoom14(page: Page): Promise<number> {
  const zoom = Number(new URL(page.url()).searchParams.get('at')?.split(',')[2]);
  return (await ringWidth(page)) * 2 ** (14 - zoom);
}

test('a star card sets the radius with a live circle', async ({ page }) => {
  const places = new PlacesMock({ saved: [NEAR] });
  await openPlacing(page, [], places);
  await star(page).click();
  const card = page.getByRole('dialog', { name: 'Nær' });
  const value = card.locator('[data-place-radius-value]');
  const caption = card.locator('[data-place-caption]');
  await expect(value).toHaveText('100 m');
  await expect(caption).toHaveText('No photos · Bergen, Vestland, Norway');
  await expect(ring(page)).toBeVisible();
  const before = await ringAtZoom14(page);

  const slider = card.getByRole('slider', { name: 'Radius of Nær' });
  await slider.focus();
  await slider.press('ArrowRight');
  await expect(value).toHaveText('150 m');
  await expect.poll(() => places.saved[0]?.radius_m).toBe(150);

  await slider.press('PageUp');
  await expect(value).toHaveText('1.5 km');
  await expect(slider).toHaveAttribute('aria-valuetext', '1.5 km');
  await expect(caption).toHaveText('1 photo · Bergen, Vestland, Norway');
  await expect.poll(() => places.saved[0]?.radius_m).toBe(1500);
  await expect.poll(() => ringAtZoom14(page)).toBeGreaterThan(before * 5);
  await expect(page.getByText('Resized Nær to 1.5 km')).toBeVisible();

  await page.keyboard.press('Escape');
  await expect(card).toHaveCount(0);
  await expect(ring(page)).toBeHidden();

  const panel = page.getByRole('complementary', { name: 'Photos in view' });
  await panel.getByRole('radio', { name: 'Places' }).click();
  const row = panel.locator(`[data-place-row="${NEAR.id}"]`);
  await expect(row).toContainText('1 photo');

  await page
    .getByRole('status')
    .filter({ hasText: 'Resized Nær to 1.5 km' })
    .getByRole('button', { name: 'Undo' })
    .click();
  await expect.poll(() => places.saved[0]?.radius_m).toBe(150);
  await expect(row).toContainText('no photos yet');
});

async function openZoomedCard(page: Page, places: PlacesMock) {
  await openPlacing(page, [], places);
  await page.goto(`/map?at=${NEAR.lat},${NEAR.lon},14.00`);
  await star(page).click();
  const card = page.locator('[data-place-card]');
  await expect(ring(page)).toBeVisible();
  return card;
}

async function grabRadius(page: Page, card: Locator) {
  const track = await card.getByRole('slider', { name: 'Radius of Nær' }).boundingBox();
  if (!track) throw new Error('slider not laid out');
  const y = track.y + track.height / 2;
  const to = (fraction: number) =>
    page.mouse.move(track.x + track.width * fraction, y, { steps: 4 });
  await to(0.3);
  await page.mouse.down();
  return { track, to };
}

async function ringGap(page: Page, card: Locator): Promise<number | null> {
  const box = await card.boundingBox();
  const circle = await ring(page).boundingBox();
  return box && circle ? Math.round(circle.y - (box.y + box.height)) : null;
}

test('the star card holds still while the radius is dragged', async ({ page }) => {
  const places = new PlacesMock({ saved: [NEAR] });
  const card = await openZoomedCard(page, places);
  const value = card.locator('[data-place-radius-value]');
  const slider = card.getByRole('slider', { name: 'Radius of Nær' });
  const before = await card.boundingBox();
  if (!before) throw new Error('card not laid out');
  const { track, to } = await grabRadius(page, card);
  for (const fraction of [0.4, 0.55, 0.7, 0.85, 0.95]) {
    const shown = await value.textContent();
    await to(fraction);
    await expect(value).not.toHaveText(shown ?? '');
    expect(await card.boundingBox()).toEqual(before);
    expect(await slider.boundingBox()).toEqual(track);
  }
  const held = await value.textContent();

  await page.evaluate((id) => {
    const w = window as unknown as { tops: number[]; gaps: number[] };
    w.tops = [];
    w.gaps = [];
    const tick = (): void => {
      const box = document.querySelector('[data-place-card]')?.getBoundingClientRect();
      const pin = document.querySelector(`[data-map-place="${id}"]`)?.getBoundingClientRect();
      if (box && pin) {
        w.tops.push(box.top);
        w.gaps.push(pin.top - box.bottom);
      }
      if (w.tops.length < 90) requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  }, NEAR.id);
  await page.mouse.up();
  await expect.poll(() => places.saved[0]?.radius_m).toBeGreaterThan(1000);
  await expect(value).toHaveText(held ?? '');
  await expect
    .poll(() => page.evaluate(() => (window as unknown as { tops: number[] }).tops.length))
    .toBe(90);
  const { tops, gaps } = await page.evaluate(() => {
    const { tops, gaps } = window as unknown as { tops: number[]; gaps: number[] };
    return { tops, gaps };
  });
  expect(Math.min(...gaps)).toBeGreaterThan(0);
  expect(new Set(tops.map(Math.round)).size).toBeGreaterThan(4);
  await expect.poll(() => ringGap(page, card)).toBe(8);
});

test('with reduced motion the star card settles outside the new radius', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const places = new PlacesMock({ saved: [NEAR] });
  const card = await openZoomedCard(page, places);
  const { to } = await grabRadius(page, card);
  await to(0.9);
  await page.mouse.up();
  await expect.poll(() => places.saved[0]?.radius_m).toBeGreaterThan(1000);
  await expect.poll(() => ringGap(page, card)).toBe(8);
});

test('PageDown on the radius jumps a decade down', async ({ page }) => {
  const places = new PlacesMock({ saved: [{ ...NEAR, radius_m: 2000 }] });
  await openPlacing(page, [], places);
  await star(page).click();
  const card = page.getByRole('dialog', { name: 'Nær' });
  await expect(card.locator('[data-place-caption]')).toHaveText(
    '1 photo · Bergen, Vestland, Norway'
  );
  const slider = card.getByRole('slider', { name: 'Radius of Nær' });
  await slider.focus();
  await slider.press('PageDown');
  await expect(card.locator('[data-place-radius-value]')).toHaveText('200 m');
  await expect(card.locator('[data-place-caption]')).toHaveText(
    'No photos · Bergen, Vestland, Norway'
  );
  await expect.poll(() => places.saved[0]?.radius_m).toBe(200);
});

test('a new place sets its radius before it is saved', async ({ page }) => {
  const places = new PlacesMock({ saved: [] });
  await openPlacing(page, [], places);
  await page.goto(`/map?at=${NEAR.lat},${NEAR.lon},14.00`);
  const area = (await page.getByRole('region', { name: 'Map of your photos' }).boundingBox())!;
  const save = page.getByRole('button', { name: 'Save place here' });
  await expect(async () => {
    await page.mouse.click(area.x + area.width / 2, area.y + area.height / 2 + 60, {
      button: 'right'
    });
    await expect(save).toBeVisible({ timeout: 1000 });
  }).toPass();
  await save.click();
  const card = page.getByRole('dialog', { name: 'New place' });
  await expect(card.locator('[data-place-caption]')).toContainText(' · Bergen, Vestland, Norway');
  await expect(card).not.toContainText('Shows up in search');
  await expect(card.locator('[data-place-radius-value]')).toHaveText('100 m');
  await expect(ring(page)).toBeVisible();
  const before = await ringAtZoom14(page);

  await card.getByRole('textbox', { name: 'Place name' }).fill('Utsikten');
  const slider = card.getByRole('slider', { name: 'Radius of Utsikten' });
  await slider.focus();
  await slider.press('PageUp');
  await expect(card.locator('[data-place-radius-value]')).toHaveText('1 km');
  await expect.poll(() => ringAtZoom14(page)).toBeGreaterThan(before * 5);
  await expect.poll(() => ringGap(page, card)).toBe(8);
  await card.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(card).toHaveCount(0);
  await expect
    .poll(() => places.saved.map((p) => [p.name, p.radius_m]))
    .toEqual([['Utsikten', 1000]]);
});

test.describe('saved place radius on the touch map', { tag: '@touch' }, () => {
  async function openRadius(page: Page) {
    await star(page).tap();
    const sheet = page.getByRole('dialog').filter({ hasText: 'Bergen, Vestland, Norway' });
    const row = sheet.getByRole('button', { name: /^Radius/ });
    await expect(sheet).toContainText('No photos · Bergen, Vestland, Norway');
    await expect(row).toContainText('100 m');
    await row.tap();
    const panel = page.locator('[data-place-radius]');
    await expect(panel).toBeVisible();
    return panel;
  }

  test('the Radius row sets the radius in its own panel', async ({ page }) => {
    const places = new PlacesMock({ saved: [NEAR] });
    await openPlacing(page, [], places);
    await expect(star(page)).toBeVisible();

    let panel = await openRadius(page);
    await expect(panel.locator('[data-place-caption]')).toHaveText(
      'No photos · Bergen, Vestland, Norway'
    );
    await expect(ring(page)).toBeVisible();
    const slider = panel.getByRole('slider', { name: 'Radius of Nær' });
    await slider.focus();
    await slider.press('PageUp');
    await expect(panel.locator('[data-place-radius-value]')).toHaveText('1 km');
    await expect(panel.locator('[data-place-caption]')).toHaveText(
      '1 photo · Bergen, Vestland, Norway'
    );
    await panel.getByRole('button', { name: 'Cancel' }).tap();
    await expect(panel).toBeHidden();
    await expect(ring(page)).toBeHidden();
    expect(places.saved[0]!.radius_m).toBe(100);

    panel = await openRadius(page);
    await expect(panel.locator('[data-place-radius-value]')).toHaveText('100 m');
    await panel.getByRole('slider', { name: 'Radius of Nær' }).focus();
    await panel.getByRole('slider', { name: 'Radius of Nær' }).press('PageUp');
    await panel.getByRole('button', { name: 'Done' }).tap();
    await expect(panel).toBeHidden();
    await expect.poll(() => places.saved[0]?.radius_m).toBe(1000);
    await expect(page.getByText('Resized Nær to 1 km')).toBeVisible();
  });

  test('a new place sets its radius in the name sheet', { tag: '@phone' }, async ({ page }) => {
    const places = new PlacesMock({ saved: [] });
    await openPlacing(page, [], places);
    const area = (await page.getByRole('region', { name: 'Map of your photos' }).boundingBox())!;
    const menu = page.getByRole('dialog').filter({ hasText: 'This spot' });
    await longPressUntil(
      page,
      { x: area.x + area.width / 2 + 30, y: area.y + area.height / 3 },
      menu
    );
    await menu.getByRole('button', { name: 'Save place here' }).tap();
    const form = page.getByRole('dialog', { name: 'New place' });
    await expect(form.getByRole('textbox', { name: 'Place name' })).toHaveValue('Bergen');
    await expect(form.locator('[data-place-radius-value]')).toHaveText('100 m');
    await expect(form).not.toContainText('Shows up in search');
    const slider = form.getByRole('slider', { name: 'Radius of Bergen' });
    await slider.focus();
    await slider.press('PageDown');
    await expect(form.locator('[data-place-radius-value]')).toHaveText('10 m');
    await form.getByRole('button', { name: 'Save', exact: true }).tap();
    await expect
      .poll(() => places.saved.map((p) => [p.name, p.radius_m]))
      .toEqual([['Bergen', 10]]);
  });
});
