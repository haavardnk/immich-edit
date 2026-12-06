import { expect, test, type Page } from '@playwright/test';
import { glideTo } from './browse';
import { gotoAsset, installMocks, json } from './helpers';
import { mockSceneGenerate, SCENE_CATALOG } from './sceneModels';

async function openPicker(page: Page): Promise<string[]> {
  await installMocks(page);
  await page.route('**/api/masks/models', (route) => route.fulfill(json(SCENE_CATALOG)));
  const classes = await mockSceneGenerate(page);
  await gotoAsset(page);
  await page.getByRole('tab', { name: 'Masks' }).click();
  await page.getByRole('button', { name: 'New mask' }).click();
  await expect(page.getByRole('button', { name: 'Scene', exact: true })).toBeVisible();
  return classes;
}

function row(page: Page, name: string) {
  return page.getByRole('button', { name, exact: true });
}

test('Scene opens its groups and a group its classes on hover', async ({ page }) => {
  const classes = await openPicker(page);
  const scene = row(page, 'Scene');
  await expect(row(page, 'Water')).toHaveCount(0);

  await glideTo(page, scene, 0.3);
  const buildings = row(page, 'Buildings & streets');
  await expect(buildings).toBeVisible();
  await expect(buildings).not.toBeFocused();
  await expect(row(page, 'Landscape')).toBeVisible();
  await expect(row(page, 'People, animals & vehicles')).toBeVisible();

  await glideTo(page, buildings, 0.3);
  const pavement = row(page, 'Pavement');
  await expect(pavement).toBeVisible();
  await expect(row(page, 'Walls')).toBeVisible();

  await glideTo(page, row(page, 'Landscape'), 0.3);
  await expect(row(page, 'Snow')).toBeVisible();
  await expect(pavement).toHaveCount(0);
  await expect(row(page, 'Sky')).toHaveCount(1);

  await glideTo(page, row(page, 'Snow'));
  await row(page, 'Snow').click();
  await expect.poll(() => classes).toEqual(['snow']);
  await expect(scene).toHaveCount(0);
});

test('the Scene flyouts open with ArrowRight and step back with ArrowLeft', async ({ page }) => {
  const classes = await openPicker(page);
  await page.waitForFunction(
    () => document.activeElement?.closest('[data-popover-content]') !== null
  );
  const scene = row(page, 'Scene');
  await scene.focus();
  await expect(scene).toBeFocused();

  await page.keyboard.press('ArrowRight');
  const landscape = row(page, 'Landscape');
  await expect(landscape).toBeFocused();
  const buildings = row(page, 'Buildings & streets');
  await buildings.focus();
  await expect(buildings).toBeFocused();

  await page.keyboard.press('ArrowRight');
  await expect(row(page, 'Buildings')).toBeFocused();
  await page.keyboard.press('ArrowLeft');
  await expect(row(page, 'Pavement')).toHaveCount(0);
  await expect(buildings).toBeFocused();

  await page.keyboard.press('ArrowLeft');
  await expect(buildings).toHaveCount(0);
  await expect(scene).toBeFocused();

  await page.keyboard.press('ArrowRight');
  await expect(landscape).toBeFocused();
  await page.keyboard.press('ArrowRight');
  await expect(row(page, 'Water')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect.poll(() => classes).toEqual(['water']);
});

test('a main picker row still picks while a group is open', async ({ page }) => {
  await openPicker(page);
  await glideTo(page, row(page, 'Scene'), 0.3);
  await glideTo(page, row(page, 'Plants'), 0.3);
  await expect(row(page, 'Flowers')).toBeVisible();

  await row(page, 'Brush').click();
  await expect(row(page, 'Scene')).toHaveCount(0);
  await expect(row(page, 'Flowers')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Reorder Brush' })).toBeVisible();
});

test('a click outside the picker closes every Scene level', async ({ page }) => {
  const classes = await openPicker(page);
  await glideTo(page, row(page, 'Scene'), 0.3);
  await glideTo(page, row(page, 'Plants'), 0.3);
  await expect(row(page, 'Flowers')).toBeVisible();

  await page.getByRole('tab', { name: 'Masks' }).click();
  await expect(row(page, 'Flowers')).toHaveCount(0);
  await expect(row(page, 'Plants')).toHaveCount(0);
  await expect(row(page, 'Scene')).toHaveCount(0);
  expect(classes).toEqual([]);
});
