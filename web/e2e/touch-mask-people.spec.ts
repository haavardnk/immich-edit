import { expect, test } from '@playwright/test';
import { tapCentre } from './touch';
import { BACK, FORWARD, openMasks, recordPushes, shapes, sheet } from './touchMasks';
import {
  EVERYONE,
  mockPeopleGenerate,
  PEOPLE_FACES,
  PEOPLE_LOCKED,
  PERSON_3,
  SCENE_CATALOG,
  SEGFORMER_CATALOG
} from './sceneModels';

test.describe('touch people masks on a phone', { tag: ['@touch', '@phone'] }, () => {
  test('People pushes the face list, back slides back, and a face picks that person', async ({
    page
  }) => {
    await openMasks(page, { faces: PEOPLE_FACES }, SCENE_CATALOG);
    const bodies = await mockPeopleGenerate(page);
    await page.getByRole('button', { name: 'All tools' }).tap();
    const dialog = sheet(page);
    const ghost = dialog.locator('[data-push-ghost]');
    const people = dialog.getByRole('button', { name: 'People', exact: true });
    const take = await recordPushes(page);

    await tapCentre(page, people);
    await expect(dialog.getByRole('button', { name: 'Back to People' })).toBeFocused();
    await expect(dialog.getByRole('button', { name: EVERYONE, exact: true })).toContainText(
      '3 people in this photo'
    );
    await expect(dialog.getByRole('button', { name: PERSON_3, exact: true })).toContainText(
      'Not named in Immich'
    );
    const hanne = dialog.getByRole('button', { name: 'Hanne Kristiansen', exact: true });
    await expect(hanne).not.toContainText('Not named in Immich');
    await expect(dialog.getByRole('button', { name: 'Hidden Hilde', exact: true })).toHaveCount(0);
    await expect(ghost).toHaveCount(0);
    expect(await take()).toEqual(FORWARD);

    await tapCentre(page, dialog.getByRole('button', { name: 'Back to People' }));
    await expect(dialog.getByRole('button', { name: 'Subject', exact: true })).toBeVisible();
    await expect(ghost).toHaveCount(0);
    expect(await take()).toEqual(BACK);

    await tapCentre(page, people);
    await tapCentre(page, hanne);
    await expect(dialog).toHaveCount(0);
    await expect
      .poll(() => bodies)
      .toEqual([{ kind: 'people', face_id: 'face-hanne', grow: 0, feather: 0 }]);
    await expect(shapes(page)).toContainText('People · Hanne Kristiansen');
  });

  test('People is dimmed and says it needs EoMT Small on SegFormer', async ({ page }) => {
    await openMasks(page, { faces: PEOPLE_FACES }, SEGFORMER_CATALOG);
    await page.getByRole('button', { name: 'All tools' }).tap();
    const people = sheet(page).getByRole('button', { name: PEOPLE_LOCKED, exact: true });
    await expect(people).toHaveAttribute('aria-disabled', 'true');
    await expect(people).toContainText('Needs EoMT Small');
    await expect(sheet(page).getByRole('button', { name: 'Scene', exact: true })).toBeVisible();
  });
});
