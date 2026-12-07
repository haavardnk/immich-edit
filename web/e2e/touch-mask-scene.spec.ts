import { expect, test, type Page } from '@playwright/test';
import { tapCentre } from './touch';
import { openMasks, shapes, sheet } from './touchMasks';
import { mockSceneGenerate, SCENE_CATALOG } from './sceneModels';

async function recordPushes(page: Page): Promise<() => Promise<string[]>> {
  await page.evaluate(() => {
    const seen: string[] = [];
    Reflect.set(window, '__pushes', seen);
    const sample = (): void => {
      for (const animation of document.getAnimations()) {
        if (animation instanceof CSSTransition || animation instanceof CSSAnimation) continue;
        const effect = animation.effect as KeyframeEffect | null;
        const target = effect?.target;
        if (!(target instanceof HTMLElement) || !target.closest('[role="dialog"]')) continue;
        const frames = effect?.getKeyframes() ?? [];
        const from = frames[0]?.translate;
        const to = frames.at(-1)?.translate;
        if (typeof from !== 'string' || typeof to !== 'string') continue;
        const side = target.hasAttribute('data-push-ghost') ? 'old' : 'new';
        const entry = `${side} ${from} > ${to}`;
        if (!seen.includes(entry)) seen.push(entry);
      }
      requestAnimationFrame(sample);
    };
    requestAnimationFrame(sample);
  });
  return () => page.evaluate(() => (Reflect.get(window, '__pushes') as string[]).splice(0).sort());
}

const FORWARD = ['new 100% > 0px', 'old 0px > -100%'];
const BACK = ['new -100% > 0px', 'old 0px > 100%'];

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
    await tapCentre(page, dialog.getByRole('button', { name: /^People, animals & vehicles/ }));
    await expect(dialog.getByRole('button', { name: 'People', exact: true })).toBeVisible();
    await tapCentre(page, dialog.getByRole('button', { name: 'Vehicles', exact: true }));
    await expect(dialog).toHaveCount(0);
    await expect.poll(() => classes).toEqual(['vehicles']);
    await expect(shapes(page)).toContainText('Scene · Vehicles');
  });
});
