import { expect, test, type Locator, type Page } from '@playwright/test';
import { restingBox } from './animations';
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

async function slideTo(page: Page, from: Locator, to: Locator): Promise<void> {
  const start = await restingBox(from);
  const end = await restingBox(to);
  const x = end.x + end.width / 2;
  await page.mouse.move(x, start.y + start.height / 2, { steps: 8 });
  await page.mouse.move(x, end.y + end.height / 2, { steps: 8 });
}

const PAST_HOVER_CLOSE_MS = 400;

function row(page: Page, name: string) {
  return page.getByRole('button', { name, exact: true });
}

test('Scene opens its groups and a group its classes on hover', async ({ page }) => {
  const classes = await openPicker(page);
  const scene = row(page, 'Scene');
  await expect(row(page, 'Water')).toHaveCount(0);
  await expect(row(page, 'People')).toHaveCount(0);

  await glideTo(page, scene, 0.3);
  const buildings = row(page, 'Buildings & streets');
  await expect(buildings).toBeVisible();
  await expect(buildings).not.toBeFocused();
  await expect(row(page, 'Landscape')).toBeVisible();
  await expect(row(page, 'People, animals & vehicles')).toBeVisible();

  await slideTo(page, scene, buildings);
  const pavement = row(page, 'Pavement');
  await expect(pavement).toBeVisible();
  await expect(row(page, 'Walls')).toBeVisible();
  await expect(row(page, 'Bridge')).toHaveCount(0);

  await glideTo(page, row(page, 'Landscape'), 0.3);
  await expect(row(page, 'Snow')).toBeVisible();
  await expect(pavement).toHaveCount(0);
  await expect(row(page, 'Sky')).toHaveCount(1);

  await slideTo(page, row(page, 'Landscape'), row(page, 'Snow'));
  await page.waitForTimeout(PAST_HOVER_CLOSE_MS);
  await expect(row(page, 'Landscape')).toBeVisible();
  await row(page, 'Snow').click();
  await expect.poll(() => classes).toEqual(['snow']);
  await expect(scene).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Scene · Snow', exact: true })).toBeVisible();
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
  await slideTo(page, row(page, 'Scene'), row(page, 'Plants'));
  await expect(row(page, 'Flowers')).toBeVisible();

  await row(page, 'Brush').click();
  await expect(row(page, 'Scene')).toHaveCount(0);
  await expect(row(page, 'Flowers')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Reorder Brush' })).toBeVisible();
});

test('leaving the Scene flyouts closes them and keeps the picker', async ({ page }) => {
  await openPicker(page);
  await glideTo(page, row(page, 'Scene'), 0.3);
  await slideTo(page, row(page, 'Scene'), row(page, 'Plants'));
  await slideTo(page, row(page, 'Plants'), row(page, 'Flowers'));
  await expect(row(page, 'Flowers')).toBeVisible();

  const photo = await page.getByRole('img', { name: 'IMG_0001.ARW' }).boundingBox();
  if (!photo) throw new Error('photo is not visible');
  await page.mouse.move(photo.x + 20, photo.y + photo.height - 20, { steps: 8 });
  await expect(row(page, 'Flowers')).toHaveCount(0);
  await expect(row(page, 'Plants')).toHaveCount(0);
  await expect(row(page, 'Scene')).toBeVisible();
});

test('a click outside the picker closes every Scene level', async ({ page }) => {
  const classes = await openPicker(page);
  await glideTo(page, row(page, 'Scene'), 0.3);
  await slideTo(page, row(page, 'Scene'), row(page, 'Plants'));
  await expect(row(page, 'Flowers')).toBeVisible();

  await page.getByRole('tab', { name: 'Masks' }).click();
  await expect(row(page, 'Flowers')).toHaveCount(0);
  await expect(row(page, 'Plants')).toHaveCount(0);
  await expect(row(page, 'Scene')).toHaveCount(0);
  expect(classes).toEqual([]);
});
