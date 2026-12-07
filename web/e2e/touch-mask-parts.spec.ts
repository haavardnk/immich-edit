import { expect, test, type Locator } from '@playwright/test';
import { restingBox } from './animations';
import { nameMismatches } from './axeHelpers';
import { tapCentre } from './touch';
import { BACK, FORWARD, openMasks, recordPushes, shapes, sheet } from './touchMasks';
import {
  EVERYONE,
  mockPeopleGenerate,
  OFFER_CATALOG,
  PARTS_CATALOG,
  PARTS_OFFER,
  PARTS_TOAST,
  PEOPLE_FACES,
  SCENE_CATALOG,
  SEGFORMER_PARTS_CATALOG
} from './sceneModels';

async function rowTop(target: Locator): Promise<{ x: number; y: number }> {
  const box = await restingBox(target);
  return { x: Math.round(box.x), y: Math.round(box.y) };
}

test.describe('touch part masks on a phone', { tag: ['@touch', '@phone'] }, () => {
  test('a person pushes their parts page, back slides back, and a part masks that person', async ({
    page
  }) => {
    await openMasks(page, { faces: PEOPLE_FACES }, PARTS_CATALOG);
    const bodies = await mockPeopleGenerate(page);
    await page.getByRole('button', { name: 'All tools' }).tap();
    const dialog = sheet(page);
    const ghost = dialog.locator('[data-push-ghost]');
    await tapCentre(page, dialog.getByRole('button', { name: 'People', exact: true }));
    const hanne = dialog.getByRole('button', { name: 'Hanne Kristiansen', exact: true });
    await expect(hanne).toBeVisible();
    await expect(ghost).toHaveCount(0);
    const take = await recordPushes(page);

    await tapCentre(page, hanne);
    const back = dialog.getByRole('button', { name: 'Back to Hanne Kristiansen' });
    await expect(back).toBeFocused();
    await expect(
      dialog.getByRole('button', { name: "Whole person Hanne's silhouette", exact: true })
    ).toBeVisible();
    const face = dialog.getByRole('group', { name: 'Face', exact: true });
    await expect(face.getByRole('button')).toHaveCount(8);
    await expect(
      dialog.getByRole('group', { name: 'Body', exact: true }).getByRole('button')
    ).toHaveText(['Skin', 'Hair', 'Hands']);
    const first = await rowTop(face.getByRole('button', { name: 'Face', exact: true }));
    const second = await rowTop(face.getByRole('button', { name: 'Face skin', exact: true }));
    expect(second.y).toBe(first.y);
    expect(second.x).toBeGreaterThan(first.x);
    await expect(ghost).toHaveCount(0);
    expect(await take()).toEqual(FORWARD);

    await tapCentre(page, back);
    await expect(dialog.getByRole('button', { name: 'Back to People' })).toBeFocused();
    await expect(ghost).toHaveCount(0);
    expect(await take()).toEqual(BACK);

    await tapCentre(page, hanne);
    await tapCentre(page, face.getByRole('button', { name: 'Lips', exact: true }));
    await expect(dialog).toHaveCount(0);
    await expect
      .poll(() => bodies)
      .toEqual([{ kind: 'parts', class: 'lips', face_id: 'face-hanne', grow: 0, feather: 0 }]);
    await expect(shapes(page)).toContainText('Lips · Hanne Kristiansen');
  });

  test('Everyone pushes a parts page that masks a part of every person', async ({ page }) => {
    await openMasks(page, { faces: PEOPLE_FACES }, PARTS_CATALOG);
    const bodies = await mockPeopleGenerate(page);
    await page.getByRole('button', { name: 'All tools' }).tap();
    const dialog = sheet(page);
    await tapCentre(page, dialog.getByRole('button', { name: 'People', exact: true }));
    await tapCentre(page, dialog.getByRole('button', { name: EVERYONE, exact: true }));
    await expect(dialog.getByRole('button', { name: 'Back to Everyone' })).toBeFocused();
    await expect(
      dialog.getByRole('button', { name: 'Whole person Every person in this photo', exact: true })
    ).toBeVisible();

    await tapCentre(page, dialog.getByRole('button', { name: 'Shoes', exact: true }));
    await expect(dialog).toHaveCount(0);
    await expect
      .poll(() => bodies)
      .toEqual([{ kind: 'parts', class: 'shoes', grow: 0, feather: 0 }]);
    await expect(shapes(page).getByRole('button', { name: 'Shoes', exact: true })).toBeVisible();
  });

  test('parts open People on SegFormer with Whole person locked', async ({ page }) => {
    await openMasks(page, { faces: PEOPLE_FACES }, SEGFORMER_PARTS_CATALOG);
    const bodies = await mockPeopleGenerate(page);
    await page.getByRole('button', { name: 'All tools' }).tap();
    const dialog = sheet(page);
    await tapCentre(page, dialog.getByRole('button', { name: 'People', exact: true }));
    await tapCentre(page, dialog.getByRole('button', { name: 'Hanne Kristiansen', exact: true }));
    const whole = dialog.getByRole('button', {
      name: 'Whole person Needs EoMT Small',
      exact: true
    });
    await expect(whole).toHaveAttribute('aria-disabled', 'true');
    await expect(whole).toContainText('Needs EoMT Small');

    await tapCentre(page, dialog.getByRole('button', { name: 'Lips', exact: true }));
    await expect(dialog).toHaveCount(0);
    await expect
      .poll(() => bodies)
      .toEqual([{ kind: 'parts', class: 'lips', face_id: 'face-hanne', grow: 0, feather: 0 }]);
  });

  test('the Face and body offer leads an admin to Settings › Models', async ({ page }) => {
    await openMasks(page, { faces: PEOPLE_FACES }, OFFER_CATALOG);
    const bodies = await mockPeopleGenerate(page);
    await page.getByRole('button', { name: 'All tools' }).tap();
    const dialog = sheet(page);
    await tapCentre(page, dialog.getByRole('button', { name: 'People', exact: true }));
    const offer = dialog.getByRole('button', { name: PARTS_OFFER, exact: true });
    await expect(offer).toHaveAttribute('aria-disabled', 'true');
    await expect(offer).toContainText('Needs a model download');
    expect(await nameMismatches(page, '[role="dialog"]')).toEqual([]);
    const person = dialog.getByRole('button', {
      name: 'Person 3 Not named in Immich',
      exact: true
    });
    const personBox = await restingBox(person);
    expect((await restingBox(offer)).y).toBeGreaterThanOrEqual(personBox.y + personBox.height - 1);
    await expect(person).toHaveCSS('border-bottom-width', '1px');

    await tapCentre(page, offer);
    await expect(page).toHaveURL('/settings/administration#models');
    expect(bodies).toEqual([]);
  });

  test('the Face and body offer tells anyone else to ask an administrator', async ({ page }) => {
    await openMasks(page, { faces: PEOPLE_FACES }, OFFER_CATALOG, { isAdmin: false });
    await page.getByRole('button', { name: 'All tools' }).tap();
    const dialog = sheet(page);
    await tapCentre(page, dialog.getByRole('button', { name: 'People', exact: true }));
    await tapCentre(page, dialog.getByRole('button', { name: PARTS_OFFER, exact: true }));
    await expect(dialog).toHaveCount(0);
    await expect(page.getByText(PARTS_TOAST)).toBeVisible();
  });

  test('the Face and body offer is absent where SAM 3 cannot run', async ({ page }) => {
    await openMasks(page, { faces: PEOPLE_FACES }, SCENE_CATALOG);
    await page.getByRole('button', { name: 'All tools' }).tap();
    const dialog = sheet(page);
    await tapCentre(page, dialog.getByRole('button', { name: 'People', exact: true }));
    await expect(
      dialog.getByRole('button', { name: 'Hanne Kristiansen', exact: true })
    ).toBeVisible();
    await expect(dialog.getByRole('button', { name: PARTS_OFFER, exact: true })).toHaveCount(0);
  });
});
