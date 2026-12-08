import { expect, test, type Page } from '@playwright/test';
import { restingBox } from './animations';
import { json, SESSION_USER, settingsGroup } from './helpers';
import { LICENCE_URL, SAM3_PARTS_MODEL } from './sceneModels';
import { tapCentre } from './touch';

const MODEL = {
  id: 'sam2_tiny',
  name: 'SAM 2 Tiny',
  kind: 'click',
  tier: 'recommended',
  license: 'Apache-2.0',
  licence_url: null as string | null,
  licence_terms: null as string | null,
  requires_acceptance: false,
  gpu_only: false,
  source: 'facebook/sam2-hiera-tiny',
  notes: 'Click to add or remove parts of a mask.',
  size_bytes: 200,
  file_count: 1,
  input_edge: 1024,
  gpu_ms: 729,
  gpu_mb: 417,
  cpu_ms: 3200,
  cpu_mb: 700,
  installed: false,
  installing: false,
  progress_bytes: 0,
  install_error: null as string | null
};

const SAM3 = { ...MODEL, ...SAM3_PARTS_MODEL };

type Installs = { id: string; body: unknown }[];

const EMPTY_JSON_REJECTION =
  'Failed to parse the request body as JSON: EOF while parsing a value at line 1 column 0';

async function installSettingsMocks(
  page: Page,
  models: () => Array<typeof MODEL>,
  onInstall?: (install: Installs[number]) => void,
  onCancel?: () => void,
  runtime = 'cpu'
): Promise<void> {
  await page.route('**/api/**', (route) => {
    const p = new URL(route.request().url()).pathname;
    if (p === '/api/setup/status') return route.fulfill(json({ configured: true }));
    if (p === '/api/auth/me') return route.fulfill(json(SESSION_USER));
    if (p === '/api/auth/sessions') return route.fulfill(json({ sessions: [] }));
    if (p === '/api/export-presets') return route.fulfill(json([]));
    if (p === '/api/admin/map-settings') {
      return route.fulfill(
        json({ styleLight: null, styleDark: null, geocoderUrl: 'https://photon.komoot.io' })
      );
    }
    if (p === '/api/masks/models')
      return route.fulfill(
        json({
          runtime,
          enabled: true,
          models: models(),
          active: {},
          semantic_classes: [],
          semantic_groups: [],
          people_masks: false,
          parts_masks: false,
          parts_available: runtime === 'auto' || runtime === 'gpu',
          parts: [],
          part_groups: []
        })
      );
    if (p.startsWith('/api/admin/models/') && p.endsWith('/install')) {
      onCancel?.();
      return route.fulfill({ status: 204 });
    }
    if (p.startsWith('/api/admin/models/')) {
      const sent = route.request();
      if (sent.headers()['content-type'] === 'application/json' && !sent.postData()) {
        return route.fulfill({
          status: 400,
          contentType: 'text/plain',
          body: EMPTY_JSON_REJECTION
        });
      }
      onInstall?.({
        id: p.slice('/api/admin/models/'.length),
        body: route.request().postDataJSON() as unknown
      });
      return route.fulfill({ status: 202, contentType: 'application/json', body: '{}' });
    }
    return route.fulfill(json({}));
  });
}

test('the models section lists models with their install state', async ({ page }) => {
  await installSettingsMocks(page, () => [MODEL]);
  await page.goto('/settings/administration#models');

  await expect(page).toHaveURL('/settings/administration#models');
  const group = settingsGroup(page, 'Models');
  await expect(group.getByText('SAM 2 Tiny')).toBeVisible();
  await expect(group.getByText('Runtime cpu')).toBeVisible();
  await expect(group.getByRole('button', { name: 'Download SAM 2 Tiny' })).toBeVisible();
  await expect(group.getByText(/installed/)).toHaveCount(0);
});

test('download button shows install progress and surfaces failures', async ({ page }) => {
  let current = { ...MODEL };
  await installSettingsMocks(
    page,
    () => [current],
    () => {
      current = { ...MODEL, installing: true, progress_bytes: 100 };
    }
  );
  await page.goto('/settings/administration');
  await page.getByRole('button', { name: 'Download SAM 2 Tiny' }).click();

  await expect(
    page.getByRole('progressbar', { name: 'SAM 2 Tiny download progress' })
  ).toHaveAttribute('aria-valuenow', '50');

  current = { ...MODEL, install_error: 'download server returned 404' };
  await expect(page.getByText('Download failed: download server returned 404')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Retry' })).toBeVisible();
});

test('a refused download names the model and the reason', async ({ page }) => {
  await installSettingsMocks(page, () => [MODEL]);
  await page.route('**/api/admin/models/sam2_tiny', (route) =>
    route.fulfill({
      status: 400,
      contentType: 'application/json',
      body: JSON.stringify({ code: 'bad_request', message: 'this model needs a GPU' })
    })
  );
  await page.goto('/settings/administration');
  await page.getByRole('button', { name: 'Download SAM 2 Tiny' }).click();

  await expect(
    settingsGroup(page, 'Models').getByText("Couldn't download SAM 2 Tiny: this model needs a GPU")
  ).toBeVisible();
  await expect(page.getByRole('button', { name: 'Download SAM 2 Tiny' })).toBeEnabled();
});

test('a running download can be cancelled', async ({ page }) => {
  let current = { ...MODEL };
  const cancels: string[] = [];
  await installSettingsMocks(
    page,
    () => [current],
    () => {
      current = { ...MODEL, installing: true, progress_bytes: 100 };
    },
    () => {
      cancels.push(current.id);
      current = { ...MODEL };
    }
  );
  await page.goto('/settings/administration');
  await page.getByRole('button', { name: 'Download SAM 2 Tiny' }).click();
  await expect(
    page.getByRole('progressbar', { name: 'SAM 2 Tiny download progress' })
  ).toBeVisible();

  await page.getByRole('button', { name: 'Cancel download SAM 2 Tiny' }).click();

  await expect(page.getByRole('button', { name: 'Download SAM 2 Tiny' })).toBeEnabled();
  await expect(
    page.getByRole('progressbar', { name: 'SAM 2 Tiny download progress' })
  ).toBeHidden();
  expect(cancels).toEqual(['sam2_tiny']);
});

test('a model under a licence asks first: Cancel sends nothing and Accept sends the acceptance', async ({
  page
}) => {
  let current = { ...SAM3 };
  const installs: Installs = [];
  await installSettingsMocks(
    page,
    () => [current],
    (install) => {
      installs.push(install);
      current = { ...SAM3, installing: true, progress_bytes: SAM3.size_bytes / 2 };
    },
    () => {
      current = { ...SAM3 };
    },
    'gpu'
  );
  await page.goto('/settings/administration#models');
  const group = settingsGroup(page, 'Models');
  await expect(group.getByRole('heading', { name: 'Face and body' })).toBeVisible();
  await expect(group.getByText('1.0 GB · 2.5 GB VRAM')).toBeVisible();
  await expect(group.getByRole('button', { name: /^Download \d+ recommended/ })).toHaveCount(0);

  const download = group.getByRole('button', { name: 'Download SAM 3', exact: true });
  await download.click();
  const dialog = page.getByRole('dialog', { name: 'Download SAM 3?' });
  await expect(dialog).toContainText(SAM3_PARTS_MODEL.licence_terms ?? '');
  await expect(dialog).toContainText('1.0 GB in 3 files · runs on the GPU only');
  await expect(dialog).toContainText(SAM3.notes);
  const read = dialog.getByRole('link', { name: 'Read the licence' });
  await expect(read).toHaveAttribute('href', LICENCE_URL);
  await expect(read).toHaveAttribute('target', '_blank');
  await expect(dialog.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await expect(dialog.getByRole('button', { name: 'Accept and download' })).not.toBeFocused();

  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(dialog).toHaveCount(0);
  expect(installs).toEqual([]);

  await download.click();
  await page
    .getByRole('dialog', { name: 'Download SAM 3?' })
    .getByRole('button', { name: 'Accept and download' })
    .click();
  await expect(dialog).toHaveCount(0);
  await expect.poll(() => installs).toEqual([{ id: 'sam3_parts', body: { accept_licence: true } }]);
  await expect(page.getByRole('progressbar', { name: 'SAM 3 download progress' })).toHaveAttribute(
    'aria-valuenow',
    '50'
  );

  await page.getByRole('button', { name: 'Cancel download SAM 3' }).click();
  await expect(download).toBeEnabled();
  expect(installs).toHaveLength(1);
});

test('Download recommended skips models that need a licence or a GPU', async ({ page }) => {
  const scene = {
    ...MODEL,
    id: 'eomt',
    name: 'EoMT Small',
    kind: 'semantic',
    size_bytes: 96_000_000
  };
  const installs: Installs = [];
  await installSettingsMocks(
    page,
    () => [scene, { ...SAM3, install_error: 'this model needs a GPU' }],
    (install) => installs.push(install)
  );
  await page.goto('/settings/administration#models');
  const group = settingsGroup(page, 'Models');

  await expect(group.getByText('Needs a GPU', { exact: true })).toBeVisible();
  await expect(group.getByText('2.5 GB VRAM · ~1.3 s GPU · SAM License')).toBeVisible();
  await expect(group.getByText(/8\.9 s CPU/)).toHaveCount(0);
  await expect(group.getByRole('button', { name: /SAM 3/ })).toHaveCount(0);
  const all = group.getByRole('button', { name: 'Download 1 recommended models' });
  await expect(all).toHaveText('Download 1 recommended (96 MB)');
  await all.click();
  await expect.poll(() => installs).toEqual([{ id: 'eomt', body: null }]);
});

test.describe('touch licence sheet', { tag: ['@touch', '@phone'] }, () => {
  test('asks in an action sheet: Cancel sends nothing and Accept sends the acceptance', async ({
    page
  }) => {
    const installs: Installs = [];
    await installSettingsMocks(
      page,
      () => [SAM3],
      (install) => installs.push(install),
      undefined,
      'gpu'
    );
    await page.goto('/settings/administration#models');
    const download = page.getByRole('button', { name: 'Download SAM 3', exact: true });
    await download.tap();
    const sheet = page.getByRole('dialog', { name: 'Download SAM 3?' });
    await expect(sheet.getByRole('button', { name: 'Accept and download' })).not.toBeFocused();
    await expect(sheet).toContainText(SAM3_PARTS_MODEL.licence_terms ?? '');
    await expect(sheet).toContainText('1.0 GB in 3 files · runs on the GPU only');
    await expect(sheet.getByRole('link', { name: 'Read the licence' })).toHaveAttribute(
      'href',
      LICENCE_URL
    );

    await tapCentre(page, sheet.getByRole('button', { name: 'Cancel' }));
    await expect(sheet).toHaveCount(0);
    expect(installs).toEqual([]);

    await download.tap();
    await tapCentre(page, sheet.getByRole('button', { name: 'Accept and download' }));
    await expect(sheet).toHaveCount(0);
    await expect
      .poll(() => installs)
      .toEqual([{ id: 'sam3_parts', body: { accept_licence: true } }]);
  });
});

async function kindHeader(page: Page, label: string, description: string) {
  const group = settingsGroup(page, 'Models');
  const heading = group.getByRole('heading', { name: label, exact: true });
  const text = group.getByText(description, { exact: true });
  await expect(heading).toBeVisible();
  await expect(text).toBeVisible();
  return { group, heading: await restingBox(heading), text: await restingBox(text) };
}

test('each mask type says what it masks beside its name, and SAM 3 is optional', async ({
  page
}) => {
  await installSettingsMocks(
    page,
    () => [{ ...MODEL, installed: true }, SAM3],
    undefined,
    undefined,
    'gpu'
  );
  await page.goto('/settings/administration#models');
  const click = await kindHeader(page, 'Click to select', 'Any object you click or box');
  const parts = await kindHeader(
    page,
    'Face and body',
    'Skin, hair, eyes, lips, teeth, hands and clothing, per person'
  );

  for (const { heading, text } of [click, parts]) {
    expect(text.x).toBeGreaterThan(heading.x + heading.width);
    expect(Math.abs(text.y + text.height / 2 - (heading.y + heading.height / 2))).toBeLessThan(4);
  }
  await expect(click.group.getByText('SAM 2 Tiny', { exact: true }).first()).toBeVisible();
  await expect(click.group.getByRole('combobox')).toHaveText(/SAM 2 Tiny/);
  await expect(click.group.getByText('optional', { exact: true })).toBeVisible();
  await expect(click.group.getByText('recommended', { exact: true })).toBeVisible();
});

test.describe('touch model descriptions', { tag: ['@touch', '@phone'] }, () => {
  test('wrap under each mask type and SAM 3 stays optional', async ({ page }) => {
    await installSettingsMocks(page, () => [MODEL, SAM3], undefined, undefined, 'gpu');
    await page.goto('/settings/administration#models');
    const parts = await kindHeader(
      page,
      'Face and body',
      'Skin, hair, eyes, lips, teeth, hands and clothing, per person'
    );

    expect(parts.text.y).toBeGreaterThanOrEqual(parts.heading.y + parts.heading.height);
    expect(Math.abs(parts.text.x - parts.heading.x)).toBeLessThan(2);
    await expect(parts.group.getByText('optional', { exact: true })).toBeVisible();
  });
});
