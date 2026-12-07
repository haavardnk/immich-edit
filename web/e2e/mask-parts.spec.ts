import { expect, test, type Locator, type Page } from '@playwright/test';
import { glideTo, PAST_HOVER_CLOSE_MS, slideTo } from './browse';
import { openPeoplePicker, pickerRow as row, savedShapes } from './maskPicker';
import { nameMismatches } from './axeHelpers';
import {
  EVERYONE,
  OFFER_CATALOG,
  PARTS_CATALOG,
  PARTS_OFFER,
  PARTS_TOAST,
  PERSON_3,
  SCENE_CATALOG,
  SEGFORMER_PARTS_CATALOG
} from './sceneModels';

const HANNE = 'Hanne Kristiansen';

async function openParts(page: Page, person: string, catalog: object = PARTS_CATALOG) {
  const picked = await openPeoplePicker(page, { catalog });
  const people = row(page, 'People');
  await glideTo(page, people, 0.3);
  const scope = row(page, person);
  await expect(scope).toBeVisible();
  await openScope(page, people, scope);
  return { ...picked, scope };
}

async function openScope(page: Page, people: Locator, scope: Locator): Promise<void> {
  await slideTo(page, people, scope);
  await expect(scope).toHaveAttribute('aria-expanded', 'true');
  await expect(page.locator('[data-parts-list]')).toHaveCount(1);
  await expect(page.getByRole('button', { name: /^Whole person/ })).toBeVisible();
}

async function pickPart(page: Page, scope: Locator, part: string): Promise<void> {
  const list = page.locator('[data-parts-list]');
  await expect(scope).toHaveAttribute('aria-expanded', 'true');
  await expect(list).toHaveCount(1);
  const target = list.getByRole('button', { name: part, exact: true });
  await slideTo(page, scope, target);
  await page.waitForTimeout(PAST_HOVER_CLOSE_MS);
  await target.click();
}

test('a person opens Whole person and the parts grouped Face, Body and Clothing', async ({
  page
}) => {
  const { bodies, saves, scope } = await openParts(page, HANNE);
  await expect(scope).toHaveAttribute('aria-expanded', 'true');
  await expect(row(page, EVERYONE)).toHaveAttribute('aria-expanded', 'false');

  const groups = page.getByRole('group');
  await expect(groups).toHaveCount(3);
  await expect(page.getByRole('group', { name: 'Face' }).getByRole('button')).toHaveText([
    'Face',
    'Face skin',
    'Eyes',
    'Iris',
    'Eyebrows',
    'Lips',
    'Teeth',
    'Mouth'
  ]);
  await expect(page.getByRole('group', { name: 'Body' }).getByRole('button')).toHaveText([
    'Skin',
    'Hair',
    'Hands'
  ]);
  await expect(page.getByRole('group', { name: 'Clothing' }).getByRole('button')).toHaveText([
    'All clothing',
    'Upper body',
    'Lower body',
    'Shoes'
  ]);

  await pickPart(page, scope, 'Lips');
  await expect
    .poll(() => bodies)
    .toEqual([{ kind: 'parts', class: 'lips', face_id: 'face-hanne', grow: 0, feather: 0 }]);
  await expect(row(page, 'People')).toHaveCount(0);
  await expect(row(page, `Lips · ${HANNE}`)).toBeVisible();
  await expect
    .poll(() => savedShapes(saves)[0]?.generated)
    .toMatchObject({
      kind: 'parts',
      class: 'lips',
      person: { face_id: 'face-hanne', person_id: 'person-hanne', label: HANNE }
    });
});

test('Whole person picks the person as before', async ({ page }) => {
  const { bodies } = await openParts(page, PERSON_3);
  await row(page, 'Whole person').click();
  await expect
    .poll(() => bodies)
    .toEqual([{ kind: 'people', face_id: 'face-3', grow: 0, feather: 0 }]);
  await expect(row(page, 'People · Person 3')).toBeVisible();
});

test('the parts flyout opens with ArrowRight, steps back with ArrowLeft and picks with Enter', async ({
  page
}) => {
  const { bodies } = await openPeoplePicker(page, { catalog: PARTS_CATALOG });
  await page.waitForFunction(
    () => document.activeElement?.closest('[data-popover-content]') !== null
  );
  const people = row(page, 'People');
  await people.focus();
  await page.keyboard.press('ArrowRight');
  await expect(row(page, EVERYONE)).toBeFocused();
  await page.keyboard.press('ArrowDown');
  const hanne = row(page, HANNE);
  await expect(hanne).toBeFocused();

  await page.keyboard.press('ArrowRight');
  const whole = row(page, 'Whole person');
  await expect(whole).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(row(page, 'Face')).toBeFocused();

  await page.keyboard.press('ArrowLeft');
  await expect(whole).toHaveCount(0);
  await expect(hanne).toBeFocused();

  await page.keyboard.press('ArrowRight');
  await expect(whole).toBeFocused();
  await page.keyboard.press('End');
  await expect(row(page, 'Shoes')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect
    .poll(() => bodies)
    .toEqual([{ kind: 'parts', class: 'shoes', face_id: 'face-hanne', grow: 0, feather: 0 }]);
  await expect(row(page, `Shoes · ${HANNE}`)).toBeVisible();
});

test('Everyone masks a part of every person and a person intersects with it', async ({ page }) => {
  const { bodies, saves, scope } = await openParts(page, EVERYONE);
  await pickPart(page, scope, 'Hair');
  await expect.poll(() => bodies).toEqual([{ kind: 'parts', class: 'hair', grow: 0, feather: 0 }]);
  await expect(
    page.getByTestId('mask-shape-row').getByRole('button', { name: 'Hair', exact: true })
  ).toBeVisible();

  await row(page, 'Intersect').click();
  const people = row(page, 'People').last();
  await glideTo(page, people, 0.3);
  const hanne = row(page, HANNE);
  await openScope(page, people, hanne);
  await pickPart(page, hanne, 'Hair');
  await expect
    .poll(() => bodies.at(-1))
    .toEqual({ kind: 'parts', class: 'hair', face_id: 'face-hanne', grow: 0, feather: 0 });
  await expect(row(page, `Hair · ${HANNE}`)).toBeVisible();
  await expect
    .poll(() => savedShapes(saves).map((shape) => shape.mode))
    .toEqual(['add', 'intersect']);
  expect(savedShapes(saves)[0]?.generated).not.toHaveProperty('person');
});

test('a part the photo lacks says so', async ({ page }) => {
  const { scope } = await openParts(page, HANNE);
  await page.route('**/api/assets/*/masks/generate', (route) =>
    route.fulfill({
      status: 400,
      contentType: 'application/json',
      body: JSON.stringify({ code: 'bad_request', message: 'no teeth found' })
    })
  );
  await pickPart(page, scope, 'Teeth');
  await expect(page.getByText('Could not build that mask. no teeth found')).toBeVisible();
});

test('without the parts model a person row picks directly', async ({ page }) => {
  const { bodies } = await openPeoplePicker(page, { catalog: SCENE_CATALOG });
  await glideTo(page, row(page, 'People'), 0.3);
  const hanne = row(page, HANNE);
  await expect(hanne).toBeVisible();
  await expect(hanne).not.toHaveAttribute('aria-expanded');
  await glideTo(page, hanne);
  await page.waitForTimeout(PAST_HOVER_CLOSE_MS);
  await expect(row(page, 'Whole person')).toHaveCount(0);
  await hanne.click();
  await expect
    .poll(() => bodies)
    .toEqual([{ kind: 'people', face_id: 'face-hanne', grow: 0, feather: 0 }]);
});

test('parts open People on SegFormer with Whole person locked', async ({ page }) => {
  const { bodies, scope } = await openParts(page, HANNE, SEGFORMER_PARTS_CATALOG);
  const whole = row(page, 'Whole person Needs EoMT Small');
  await expect(whole).toHaveAttribute('aria-disabled', 'true');
  await expect(whole).toContainText('Needs EoMT Small');
  expect(await nameMismatches(page, '[data-parts-list]')).toEqual([]);

  await pickPart(page, scope, 'Lips');
  await expect
    .poll(() => bodies)
    .toEqual([{ kind: 'parts', class: 'lips', face_id: 'face-hanne', grow: 0, feather: 0 }]);
  await expect(row(page, `Lips · ${HANNE}`)).toBeVisible();
});

test('the parts flyout scrolls inside a short viewport', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 700 });
  await openParts(page, HANNE);
  const list = page.locator('[data-parts-list]');
  await expect
    .poll(() =>
      list.evaluate((node) => {
        const box = node.getBoundingClientRect();
        return {
          scrolls: node.scrollHeight > node.clientHeight,
          inside: box.top >= 0 && box.bottom <= window.innerHeight
        };
      })
    )
    .toEqual({ scrolls: true, inside: true });
  const last = list.getByRole('button', { name: 'Shoes', exact: true });
  await last.scrollIntoViewIfNeeded();
  await expect(last).toBeInViewport();
});

test.describe('the Face and body offer', () => {
  test('closes the People list for an admin and leads to Settings › Models', async ({ page }) => {
    const { bodies } = await openPeoplePicker(page, { catalog: OFFER_CATALOG });
    await glideTo(page, row(page, 'People'), 0.3);
    const offer = row(page, PARTS_OFFER);
    await expect(offer).toBeVisible();
    await expect(offer).toHaveAttribute('aria-disabled', 'true');
    await expect(offer).toContainText('Needs a model download');
    await expect(row(page, HANNE)).not.toHaveAttribute('aria-expanded');
    const rows = page.locator('[data-people-list] [data-menu-row]');
    await expect(rows.last()).toHaveAccessibleName(PARTS_OFFER);
    expect(await nameMismatches(page, '[data-people-list]')).toEqual([]);

    await slideTo(page, row(page, 'People'), offer);
    await offer.click({ force: true });
    await expect(page).toHaveURL('/settings/administration#models');
    expect(bodies).toEqual([]);
  });

  test('tells anyone else to ask an administrator', async ({ page }) => {
    const { bodies } = await openPeoplePicker(page, { catalog: OFFER_CATALOG, isAdmin: false });
    await glideTo(page, row(page, 'People'), 0.3);
    const offer = row(page, PARTS_OFFER);
    await slideTo(page, row(page, 'People'), offer);
    await offer.click({ force: true });
    await expect(page.getByText(PARTS_TOAST)).toBeVisible();
    await expect(page).toHaveURL(/\/assets\//);
    expect(bodies).toEqual([]);
  });

  test('is absent where SAM 3 cannot run', async ({ page }) => {
    await openPeoplePicker(page, { catalog: SCENE_CATALOG });
    await glideTo(page, row(page, 'People'), 0.3);
    await expect(row(page, HANNE)).toBeVisible();
    await expect(row(page, PARTS_OFFER)).toHaveCount(0);
  });

  test('gives way to the person flyouts once SAM 3 is ready', async ({ page }) => {
    await openPeoplePicker(page, { catalog: PARTS_CATALOG });
    await glideTo(page, row(page, 'People'), 0.3);
    await expect(row(page, HANNE)).toHaveAttribute('aria-expanded', 'false');
    await expect(row(page, PARTS_OFFER)).toHaveCount(0);
  });
});
