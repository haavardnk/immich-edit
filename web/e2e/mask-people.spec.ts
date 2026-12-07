import { expect, test, type Locator, type Page } from '@playwright/test';
import { glideTo, PAST_HOVER_CLOSE_MS, slideTo } from './browse';
import { gotoAsset, installMocks, json } from './helpers';
import {
  EVERYONE,
  mockPeopleGenerate,
  PEOPLE_FACES,
  PEOPLE_LOCKED,
  PERSON_3,
  SCENE_CATALOG,
  SEGFORMER_CATALOG,
  type GenerateBody
} from './sceneModels';

type Saved = {
  manifest?: {
    ops?: {
      masks?: {
        layers?: { components?: { mode?: string; generated?: Record<string, unknown> }[] }[];
      };
    };
  };
};

async function openPicker(
  page: Page,
  {
    catalog = SCENE_CATALOG,
    faces = PEOPLE_FACES
  }: { catalog?: object; faces?: typeof PEOPLE_FACES } = {}
): Promise<{ bodies: GenerateBody[]; saves: Saved[] }> {
  const saves: Saved[] = [];
  await installMocks(page, {
    faces,
    onSave: (body) => saves.push(body as Saved)
  });
  await page.route('**/api/masks/models', (route) => route.fulfill(json(catalog)));
  const bodies = await mockPeopleGenerate(page);
  await gotoAsset(page);
  await page.getByRole('tab', { name: 'Masks' }).click();
  await page.getByRole('button', { name: 'New mask' }).click();
  await expect(row(page, 'Subject')).toBeVisible();
  return { bodies, saves };
}

function row(page: Page, name: string): Locator {
  return page.getByRole('button', { name, exact: true });
}

function savedShapes(saves: Saved[]): { mode?: string; generated?: Record<string, unknown> }[] {
  return saves.at(-1)?.manifest?.ops?.masks?.layers?.[0]?.components ?? [];
}

test('People lists everyone and each face, and a face picks that person', async ({ page }) => {
  const { bodies, saves } = await openPicker(page);
  const people = row(page, 'People');
  await expect(row(page, EVERYONE)).toHaveCount(0);

  await glideTo(page, people, 0.3);
  const everyone = row(page, EVERYONE);
  await expect(everyone).toBeVisible();
  await expect(everyone).not.toBeFocused();
  await expect(everyone).toContainText('3');
  await expect(row(page, 'Hanne Kristiansen')).toBeVisible();
  await expect(row(page, PERSON_3)).toBeVisible();
  await expect(row(page, 'Hidden Hilde')).toHaveCount(0);

  const ola = row(page, 'Ola Nordmann');
  await slideTo(page, people, ola);
  await ola.click();
  await expect
    .poll(() => bodies)
    .toEqual([{ kind: 'people', face_id: 'face-ola', grow: 0, feather: 0 }]);
  await expect(people).toHaveCount(0);
  await expect(row(page, 'People · Ola Nordmann')).toBeVisible();
  await expect
    .poll(() => savedShapes(saves)[0]?.generated?.person)
    .toEqual({ face_id: 'face-ola', person_id: 'person-ola', label: 'Ola Nordmann' });
});

test('moving between People and Scene keeps one flyout open', async ({ page }) => {
  await openPicker(page);
  const people = row(page, 'People');
  const scene = row(page, 'Scene');
  const everyone = row(page, EVERYONE);
  const landscape = row(page, 'Landscape');

  await glideTo(page, people, 0.3);
  await expect(everyone).toBeVisible();
  await glideTo(page, scene, 0.3);
  await expect(landscape).toBeVisible();
  await expect(everyone).toHaveCount(0);
  await glideTo(page, people, 0.3);
  await expect(everyone).toBeVisible();
  await expect(landscape).toHaveCount(0);

  await scene.focus();
  await page.keyboard.press('ArrowRight');
  await expect(landscape).toBeFocused();
  await expect(everyone).toHaveCount(0);

  await glideTo(page, row(page, 'Sky'), 0.3);
  await glideTo(page, people, 0.3);
  await expect(everyone).toBeVisible();
  await expect(landscape).toHaveCount(0);
});

test('a crowded photo scrolls the People list inside the viewport', async ({ page }) => {
  const crowd = Array.from({ length: 25 }, (_, index) => ({
    ...PEOPLE_FACES[0]!,
    face_id: `face-${index}`,
    person_id: `person-${index}`,
    label: `Guest ${index + 1}`
  }));
  await openPicker(page, { faces: crowd });
  await glideTo(page, row(page, 'People'), 0.3);
  const list = page.locator('[data-people-list]');
  await expect(list.getByRole('button', { name: 'Guest 1', exact: true })).toBeVisible();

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
  const last = list.getByRole('button', { name: 'Guest 25', exact: true });
  await last.scrollIntoViewIfNeeded();
  await expect(last).toBeInViewport();
});

test('the People flyout opens with ArrowRight, steps back with ArrowLeft and picks with Enter', async ({
  page
}) => {
  const { bodies } = await openPicker(page);
  await page.waitForFunction(
    () => document.activeElement?.closest('[data-popover-content]') !== null
  );
  const people = row(page, 'People');
  await people.focus();
  await expect(people).toBeFocused();

  await page.keyboard.press('ArrowRight');
  const everyone = row(page, EVERYONE);
  await expect(everyone).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(row(page, 'Hanne Kristiansen')).toBeFocused();

  await page.keyboard.press('ArrowLeft');
  await expect(everyone).toHaveCount(0);
  await expect(people).toBeFocused();

  await page.keyboard.press('ArrowRight');
  await expect(everyone).toBeFocused();
  await page.keyboard.press('End');
  await expect(row(page, PERSON_3)).toBeFocused();
  await page.keyboard.press('Enter');
  await expect
    .poll(() => bodies)
    .toEqual([{ kind: 'people', face_id: 'face-3', grow: 0, feather: 0 }]);
  await expect(row(page, 'People · Person 3')).toBeVisible();
});

test('Everyone starts a mask and a person intersects with it', async ({ page }) => {
  const { bodies, saves } = await openPicker(page);
  await glideTo(page, row(page, 'People'), 0.3);
  await slideTo(page, row(page, 'People'), row(page, EVERYONE));
  await row(page, EVERYONE).click();
  await expect.poll(() => bodies).toEqual([{ kind: 'people', grow: 0, feather: 0 }]);
  await expect(
    page.getByTestId('mask-shape-row').getByRole('button', { name: 'People', exact: true })
  ).toBeVisible();
  await expect(row(page, EVERYONE)).toHaveCount(0);

  await row(page, 'Intersect').click();
  const people = row(page, 'People').last();
  await glideTo(page, people, 0.3);
  const hanne = row(page, 'Hanne Kristiansen');
  await slideTo(page, people, hanne);
  await hanne.click();
  await expect
    .poll(() => bodies.at(-1))
    .toEqual({ kind: 'people', face_id: 'face-hanne', grow: 0, feather: 0 });
  await expect(row(page, 'People · Hanne Kristiansen')).toBeVisible();
  await expect
    .poll(() => savedShapes(saves).map((shape) => shape.mode))
    .toEqual(['add', 'intersect']);
  expect(savedShapes(saves)[0]?.generated).not.toHaveProperty('person');
});

test('a photo without faces offers Everyone only', async ({ page }) => {
  await openPicker(page, { faces: [] });
  await glideTo(page, row(page, 'People'), 0.3);
  const everyone = row(page, 'Everyone');
  await expect(everyone).toBeVisible();
  await expect(everyone).toHaveText('Everyone');
  await expect(row(page, 'Hanne Kristiansen')).toHaveCount(0);
});

test('a people mask that finds nobody says why', async ({ page }) => {
  await openPicker(page);
  await page.route('**/api/assets/*/masks/generate', (route) =>
    route.fulfill({
      status: 400,
      contentType: 'application/json',
      body: JSON.stringify({ code: 'bad_request', message: 'no person found at this face' })
    })
  );
  await glideTo(page, row(page, 'People'), 0.3);
  await slideTo(page, row(page, 'People'), row(page, PERSON_3));
  await row(page, PERSON_3).click();
  await expect(
    page.getByText('Could not build that mask. no person found at this face')
  ).toBeVisible();
});

test('a face Immich no longer knows reloads the face list on the next open', async ({ page }) => {
  const faceLoads: string[] = [];
  page.on('request', (request) => {
    if (/\/api\/assets\/[^/]+\/faces$/.test(new URL(request.url()).pathname))
      faceLoads.push(request.url());
  });
  await openPicker(page);
  await page.route('**/api/assets/*/masks/generate', (route) =>
    route.fulfill({
      status: 400,
      contentType: 'application/json',
      body: JSON.stringify({ code: 'bad_request', message: 'unknown face' })
    })
  );
  await glideTo(page, row(page, 'People'), 0.3);
  await slideTo(page, row(page, 'People'), row(page, 'Ola Nordmann'));
  await row(page, 'Ola Nordmann').click();
  await expect(page.getByText('Could not build that mask. unknown face')).toBeVisible();
  expect(faceLoads).toHaveLength(1);

  await page.getByRole('button', { name: 'New mask' }).click();
  await expect.poll(() => faceLoads.length).toBe(2);
});

test('People stays locked until EoMT is the Scene model', async ({ page }) => {
  const { bodies } = await openPicker(page, { catalog: SEGFORMER_CATALOG });
  const people = row(page, PEOPLE_LOCKED);
  await expect(people).toHaveAttribute('aria-disabled', 'true');
  await expect(people).toContainText('Needs EoMT Small');
  await glideTo(page, people, 0.3);
  await page.waitForTimeout(PAST_HOVER_CLOSE_MS);
  await expect(page.getByRole('button', { name: /^Everyone/ })).toHaveCount(0);

  await people.click({ force: true });
  await expect(page).toHaveURL(/\/settings\/administration/);
  expect(bodies).toEqual([]);
});
