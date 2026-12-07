import { expect, test } from '@playwright/test';
import { tapCentre } from './touch';
import { BACK, FORWARD, openMasks, recordPushes, shapes, sheet } from './touchMasks';
import { mockSceneGenerate, SCENE_CATALOG } from './sceneModels';

test.describe('touch scene classes on a phone', { tag: ['@touch', '@phone'] }, () => {
  test('Scene pushes groups, a group pushes classes, and back rows slide back', async ({
    page
  }) => {
    await openMasks(page, {}, SCENE_CATALOG);
    const classes = await mockSceneGenerate(page);
    await page.getByRole('button', { name: 'All tools' }).tap();
    const dialog = sheet(page);
    const ghost = dialog.locator('[data-push-ghost]');
    const take = await recordPushes(page);

    await tapCentre(page, dialog.getByRole('button', { name: 'Scene', exact: true }));
    const buildings = dialog.getByRole('button', { name: /^Buildings & streets/ });
    await expect(buildings).toContainText('Buildings, Walls, Pavement');
    await expect(dialog.getByRole('button', { name: /^Landscape/ })).toContainText('Water, Snow');
    await expect(ghost).toHaveCount(0);
    expect(await take()).toEqual(FORWARD);

    await expect(dialog.getByRole('button', { name: 'Back to Scene' })).toBeFocused();

    await tapCentre(page, buildings);
    await expect(dialog.getByRole('button', { name: 'Pavement', exact: true })).toBeVisible();
    await expect(dialog.getByRole('button', { name: 'Back to Buildings & streets' })).toBeFocused();
    await expect(ghost).toHaveCount(0);
    expect(await take()).toEqual(FORWARD);

    await tapCentre(page, dialog.getByRole('button', { name: 'Back to Buildings & streets' }));
    await expect(buildings).toBeVisible();
    await expect(ghost).toHaveCount(0);
    expect(await take()).toEqual(BACK);

    await tapCentre(page, dialog.getByRole('button', { name: 'Back to Scene' }));
    await expect(dialog.getByRole('button', { name: 'Subject', exact: true })).toBeVisible();
    await expect(ghost).toHaveCount(0);
    expect(await take()).toEqual(BACK);

    await tapCentre(page, dialog.getByRole('button', { name: 'Scene', exact: true }));
    await tapCentre(page, dialog.getByRole('button', { name: /^Animals & vehicles/ }));
    await expect(dialog.getByRole('button', { name: 'Animals', exact: true })).toBeVisible();
    await tapCentre(page, dialog.getByRole('button', { name: 'Vehicles', exact: true }));
    await expect(dialog).toHaveCount(0);
    await expect.poll(() => classes).toEqual(['vehicles']);
    await expect(shapes(page)).toContainText('Scene · Vehicles');
  });
});
