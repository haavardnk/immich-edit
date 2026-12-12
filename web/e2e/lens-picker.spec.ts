import { expect, test, type Page } from '@playwright/test';
import { ASSET_ID, gotoAsset, installMocks, json, NEUTRAL_RECORD, numberedAssets } from './helpers';
import { mockLibrary } from './touchShell';

const AUTO_LENS = 'Sony FE 35mm f/1.8';
const SIGMA = 'Sigma 24-70mm F2.8 DG DN | Art';

const CHOICES = [
  { name: 'Sigma 35mm F1.4 DG HSM | A', maker: 'Sigma', adapted: true },
  { name: SIGMA, maker: 'Sigma', adapted: false },
  { name: AUTO_LENS, maker: 'Sony', adapted: false },
  { name: 'Tamron 28-75mm f/2.8 Di III VXD G2 A063', maker: 'Tamron', adapted: false }
];

function profile(lens: string, k1: number, picked: boolean): Record<string, unknown> {
  return {
    matched: true,
    picked,
    lens,
    focal_length: 35,
    aperture: 1.8,
    auto: true,
    edits: {
      k1,
      k2: 0,
      k3: 0,
      vk1: -0.3,
      vk2: 0,
      vk3: 0,
      ca_red_scale_x10000: 0,
      ca_blue_scale_x10000: 0
    }
  };
}

async function mockProfiles(page: Page, picks: string[], unfit: string[] = []): Promise<void> {
  await page.route(
    (url) => url.pathname.endsWith('/lens-profile'),
    (route) => {
      const lens = new URL(route.request().url()).searchParams.get('lens');
      if (lens) picks.push(lens);
      const fits = lens !== null && !unfit.includes(lens);
      return route.fulfill(
        json(fits ? profile(lens, -0.05, true) : profile(AUTO_LENS, -0.1, false))
      );
    }
  );
  await page.route(
    (url) => url.pathname.endsWith('/lens-profiles'),
    (route) => route.fulfill(json(CHOICES))
  );
}

function savedLens(saves: Array<Record<string, unknown>>): unknown {
  const manifest = saves.at(-1)?.manifest as { ops?: Record<string, { profile_lens?: string }> };
  return manifest?.ops?.lens_profile?.profile_lens ?? null;
}

test('a lens profile picked by hand replaces the automatic match until undone', async ({
  page
}) => {
  const saves: Array<Record<string, unknown>> = [];
  const picks: string[] = [];
  await installMocks(page, {
    previewMeta: { is_raw: true },
    editRecord: { ...NEUTRAL_RECORD, manifest: { schema_version: 5, ops: {} } },
    onSave: (body) => saves.push(body)
  });
  await mockProfiles(page, picks);
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Lens Corrections', exact: true }).click();
  const trigger = page.getByRole('button', { name: `Auto · ${AUTO_LENS}` });
  await expect(trigger).toBeVisible();
  await expect(page.locator('[data-lens-shot]')).toHaveText('35mm · f/1.8');
  await expect(page.getByText('Enable Profile Corrections · Auto')).toBeVisible();

  await trigger.click();
  const content = page.locator('[data-popover-content]');
  const autoRow = content.getByRole('button', { name: /^Auto match/ });
  await expect(autoRow).toContainText(AUTO_LENS);
  const search = content.getByRole('combobox', { name: 'Lens profiles' });
  await search.click();
  const list = content.getByRole('listbox', { name: 'Lens profiles' });
  const [autoBox, listBox] = await Promise.all([autoRow.boundingBox(), list.boundingBox()]);
  expect(autoBox && listBox && listBox.y >= autoBox.y + autoBox.height).toBe(true);
  await expect(content.getByRole('option', { name: /Sigma 35mm F1\.4 DG HSM \| A/ })).toContainText(
    'Adapted'
  );
  await search.pressSequentially('24-70');
  await expect(page.getByRole('option')).toHaveCount(1);
  await page.getByRole('option', { name: SIGMA }).click();

  const picked = page.getByRole('button', { name: SIGMA, exact: true });
  await expect(picked).toBeVisible();
  await expect(content).toHaveCount(0);
  await expect(page.getByLabel('Enable Profile Corrections')).toBeChecked();
  await expect(page.getByText('Enable Profile Corrections · Auto')).toHaveCount(0);
  expect(picks).toEqual([SIGMA]);
  await expect.poll(() => savedLens(saves)).toBe(SIGMA);

  await page.keyboard.press('ControlOrMeta+z');
  await expect(page.getByRole('button', { name: `Auto · ${AUTO_LENS}` })).toBeVisible();
  await page.keyboard.press('ControlOrMeta+Shift+z');
  await expect(picked).toBeVisible();
  expect(picks).toEqual([SIGMA]);

  await picked.click();
  const cleared = page.waitForRequest(
    (request) => request.method() === 'DELETE' && request.url().endsWith('/edits')
  );
  await page
    .locator('[data-popover-content]')
    .getByRole('button', { name: /^Auto match/ })
    .click();
  await expect(page.getByRole('button', { name: `Auto · ${AUTO_LENS}` })).toBeVisible();
  await expect(page.getByText('Enable Profile Corrections · Auto')).toBeVisible();
  await cleared;
});

test("a pasted lens pick takes the target photo's coefficients", async ({ page }) => {
  const [first, second] = numberedAssets(2);
  const lensK1: Record<string, number> = { [first!.id]: -0.05, [second!.id]: -0.02 };
  const saves: Array<{ id: string; k1: unknown; lens: unknown }> = [];
  await installMocks(page, {
    assets: [first!, second!],
    previewMeta: { is_raw: true },
    editRecord: { ...NEUTRAL_RECORD, manifest: { schema_version: 5, ops: {} } }
  });
  await page.route(
    (url) => url.pathname.endsWith('/lens-profile'),
    (route) => {
      const url = new URL(route.request().url());
      const id = url.pathname.split('/').at(-2) ?? '';
      const lens = url.searchParams.get('lens');
      return route.fulfill(json(profile(lens ?? AUTO_LENS, lensK1[id] ?? 0, lens !== null)));
    }
  );
  await page.route(
    (url) => url.pathname.endsWith('/lens-profiles'),
    (route) => route.fulfill(json(CHOICES))
  );
  page.on('request', (request) => {
    const saved = request.url().match(/\/assets\/([^/]+)\/edits$/);
    if (!saved || request.method() !== 'PUT') return;
    const body = request.postDataJSON() as {
      manifest?: { ops?: { lens_profile?: { k1?: number; profile_lens?: string } } };
    };
    const op = body.manifest?.ops?.lens_profile;
    saves.push({ id: saved[1]!, k1: op?.k1, lens: op?.profile_lens });
  });
  await page.goto('/photos');
  await page.getByRole('link', { name: 'Edit', exact: true }).first().click();

  await page.getByRole('button', { name: 'Lens Corrections', exact: true }).click();
  await page.getByRole('button', { name: `Auto · ${AUTO_LENS}` }).click();
  const search = page
    .locator('[data-popover-content]')
    .getByRole('combobox', { name: 'Lens profiles' });
  await search.click();
  await page.getByRole('option', { name: SIGMA }).click();
  await expect.poll(() => saves.at(-1)).toEqual({ id: first!.id, k1: -0.05, lens: SIGMA });

  await page.getByRole('button', { name: 'Copy edits', exact: true }).click();
  const copy = page.getByRole('dialog', { name: 'Copy settings' });
  await copy.getByRole('button', { name: 'Copy', exact: true }).click();
  await expect(copy).toBeHidden();

  await page.keyboard.press('ArrowRight');
  await expect(page).toHaveURL(new RegExp(`/assets/${second!.id}`));
  await expect(page.getByRole('button', { name: 'Paste edits', exact: true })).toBeEnabled();
  await page.keyboard.press('ControlOrMeta+v');
  await expect.poll(() => saves.at(-1)).toEqual({ id: second!.id, k1: -0.02, lens: SIGMA });
});

test('a pick that does not fit the photo falls back to the automatic match', async ({ page }) => {
  const canon = 'Canon EF 50mm f/1.8 STM';
  const picks: string[] = [];
  await installMocks(page, {
    previewMeta: { is_raw: true },
    editRecord: {
      ...NEUTRAL_RECORD,
      manifest: {
        schema_version: 5,
        ops: {
          lens_profile: {
            profile_enabled: true,
            profile_lens: canon,
            distortion_amount: 100,
            vignette_amount: 100
          }
        }
      }
    }
  });
  await mockProfiles(page, picks, [canon]);
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Lens Corrections', exact: true }).click();
  await expect(page.getByRole('button', { name: canon, exact: true })).toBeVisible();
  await expect(page.locator('[data-lens-unfit]')).toHaveText(
    'Not available for this camera · using Auto match'
  );
  await expect(page.getByLabel('Enable Profile Corrections')).toBeChecked();
  expect(picks).toEqual([canon]);
});

test('unticking corrections dims the picker until they are ticked again', async ({ page }) => {
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    previewMeta: { is_raw: true },
    editRecord: { ...NEUTRAL_RECORD, manifest: { schema_version: 5, ops: {} } },
    onSave: (body) => saves.push(body)
  });
  await mockProfiles(page, []);
  await gotoAsset(page);

  await page.getByRole('button', { name: 'Lens Corrections', exact: true }).click();
  const trigger = page.getByRole('button', { name: `Auto · ${AUTO_LENS}` });
  await expect(trigger).toBeVisible();
  await expect(trigger).not.toHaveAttribute('data-off');
  await expect(page.locator('[data-lens-off]')).toHaveCount(0);

  const toggle = page.getByLabel('Enable Profile Corrections');
  await toggle.click();
  await expect(toggle).not.toBeChecked();
  await expect(trigger).toHaveAttribute('data-off', 'true');
  await expect(page.locator('[data-lens-off]')).toHaveText('\u00a0· Corrections off');
  await expect(page.locator('[data-lens-shot]')).toHaveText('35mm · f/1.8');
  await expect
    .poll(() => {
      const manifest = saves.at(-1)?.manifest as {
        ops?: Record<string, { profile_enabled?: boolean }>;
      };
      return manifest?.ops?.lens_profile?.profile_enabled;
    })
    .toBe(false);

  await trigger.click();
  await expect(
    page.locator('[data-popover-content]').getByRole('button', { name: /^Auto match/ })
  ).toBeVisible();
  await page.keyboard.press('Escape');

  await toggle.click();
  await expect(toggle).toBeChecked();
  await expect(trigger).not.toHaveAttribute('data-off');
  await expect(page.locator('[data-lens-off]')).toHaveCount(0);
});

async function pickByTouch(page: Page): Promise<void> {
  const picks: string[] = [];
  await mockLibrary(page, { previewMeta: { is_raw: true } });
  await mockProfiles(page, picks);
  await page.goto(`/assets/${ASSET_ID}`);
  await expect(page.getByRole('slider', { name: 'Exposure' })).toBeVisible();
  await page
    .getByRole('tablist', { name: 'Develop groups' })
    .getByRole('tab', { name: 'Optics' })
    .tap();
  const trigger = page.getByRole('button', { name: `Auto · ${AUTO_LENS}` });
  await expect(trigger).toBeVisible();
  expect((await trigger.boundingBox())?.height ?? 0).toBeGreaterThanOrEqual(44);

  await trigger.tap();
  const sheet = page.getByRole('dialog', { name: 'Lens profile' });
  await expect(sheet).toBeVisible();
  await expect(sheet.getByRole('option')).toHaveCount(CHOICES.length);
  await sheet.getByRole('option', { name: /Tamron 28-75mm/ }).tap();

  await expect(sheet).toHaveCount(0);
  await expect(
    page.getByRole('button', { name: 'Tamron 28-75mm f/2.8 Di III VXD G2 A063', exact: true })
  ).toBeVisible();
  const toggle = page.getByLabel('Enable Profile Corrections');
  await expect(toggle).toBeChecked();
  expect(picks).toEqual(['Tamron 28-75mm f/2.8 Di III VXD G2 A063']);

  await toggle.tap();
  await expect(toggle).not.toBeChecked();
  await expect(page.locator('[data-lens-off]')).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Tamron 28-75mm f/2.8 Di III VXD G2 A063', exact: true })
  ).toHaveAttribute('data-off', 'true');
}

test.describe('lens profile picker on touch', { tag: '@touch' }, () => {
  test('the picker opens as a sheet and a tap applies the lens', async ({ page }) => {
    await pickByTouch(page);
  });
});

test.describe('lens profile picker in phone landscape', { tag: ['@touch', '@phone'] }, () => {
  test.use({ viewport: { width: 852, height: 393 } });

  test('the picker opens as a sheet and a tap applies the lens', async ({ page }) => {
    await pickByTouch(page);
  });
});
