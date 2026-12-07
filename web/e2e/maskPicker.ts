import { expect, type Locator, type Page } from '@playwright/test';
import { gotoAsset, installMocks, json, SESSION_USER } from './helpers';
import { mockPeopleGenerate, PEOPLE_FACES, SCENE_CATALOG, type GenerateBody } from './sceneModels';

type SavedShape = { mode?: string; generated?: Record<string, unknown> };

type Saved = {
  manifest?: { ops?: { masks?: { layers?: { components?: SavedShape[] }[] } } };
};

export async function openPeoplePicker(
  page: Page,
  {
    catalog = SCENE_CATALOG,
    faces = PEOPLE_FACES,
    isAdmin = true
  }: { catalog?: object; faces?: typeof PEOPLE_FACES; isAdmin?: boolean } = {}
): Promise<{ bodies: GenerateBody[]; saves: Saved[] }> {
  const saves: Saved[] = [];
  await installMocks(page, {
    faces,
    onSave: (body) => saves.push(body as Saved)
  });
  await page.route('**/api/masks/models', (route) => route.fulfill(json(catalog)));
  if (!isAdmin) {
    await page.route('**/api/auth/me', (route) =>
      route.fulfill(json({ ...SESSION_USER, is_admin: false }))
    );
  }
  const bodies = await mockPeopleGenerate(page);
  await gotoAsset(page);
  await page.getByRole('tab', { name: 'Masks' }).click();
  await page.getByRole('button', { name: 'New mask' }).click();
  await expect(pickerRow(page, 'Subject')).toBeVisible();
  return { bodies, saves };
}

export function pickerRow(page: Page, name: string): Locator {
  return page.getByRole('button', { name, exact: true });
}

export function savedShapes(saves: Saved[]): SavedShape[] {
  return saves.at(-1)?.manifest?.ops?.masks?.layers?.[0]?.components ?? [];
}
