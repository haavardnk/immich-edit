import { expect, type Locator, type Page } from '@playwright/test';
import { ASSET_ID, json, SESSION_USER, type InstallOpts } from './helpers';
import { mockLibrary } from './touchShell';

export const MASK_MODELS = [
  { id: 'ormbg', kind: 'subject', installed: true },
  { id: 'skyseg', kind: 'sky', installed: true },
  { id: 'depth', kind: 'depth', installed: false },
  { id: 'sam', kind: 'click', installed: true }
];

const MASK_CATALOG = {
  runtime: 'cpu',
  enabled: true,
  models: MASK_MODELS,
  active: {},
  semantic_classes: [],
  semantic_groups: [],
  people_masks: false,
  parts_masks: false,
  parts_available: false,
  parts: [],
  part_groups: []
};

export async function openMasks(
  page: Page,
  opts: InstallOpts = {},
  catalog: object = MASK_CATALOG,
  { isAdmin = true }: { isAdmin?: boolean } = {}
): Promise<void> {
  await mockLibrary(page, opts);
  await page.route('**/api/masks/models', (route) => route.fulfill(json(catalog)));
  if (!isAdmin) {
    await page.route('**/api/auth/me', (route) =>
      route.fulfill(json({ ...SESSION_USER, is_admin: false }))
    );
  }
  await page.goto(`/assets/${ASSET_ID}`);
  await expect(page.locator('html')).toHaveAttribute('data-layout', 'touch');
  await modes(page).getByRole('tab', { name: 'Masks' }).tap();
  await expect(
    page
      .getByRole('region', { name: 'New mask' })
      .or(page.getByRole('button', { name: 'New mask' }))
  ).toBeVisible();
}

export function modes(page: Page): Locator {
  return page.getByRole('tablist', { name: 'Editor modes' });
}

export function sheet(page: Page): Locator {
  return page.getByRole('dialog');
}

export function cards(page: Page): Locator {
  return page.getByTestId('mask-layer-card');
}

export function shapes(page: Page): Locator {
  return page.getByTestId('mask-shape-row');
}

export async function addFromSheet(page: Page, trigger: Locator, tool: string): Promise<void> {
  await trigger.tap();
  await sheet(page).getByRole('button', { name: tool, exact: true }).tap();
  await expect(sheet(page)).toHaveCount(0);
}

export type SavedLayer = { name?: string; invert?: boolean; components?: { invert?: boolean }[] };

export function savedLayers(saves: Array<Record<string, unknown>>): SavedLayer[] {
  const body = saves.at(-1) as { manifest?: { ops?: { masks?: { layers?: SavedLayer[] } } } };
  return body?.manifest?.ops?.masks?.layers ?? [];
}

export async function recordPushes(page: Page): Promise<() => Promise<string[]>> {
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

export const FORWARD = ['new 100% > 0px', 'old 0px > -100%'];
export const BACK = ['new -100% > 0px', 'old 0px > 100%'];
