import { expect, test, type Locator, type Page, type Request } from '@playwright/test';
import {
  ASSET_ID,
  gotoAsset,
  installMocks,
  jobsPanel,
  jobToasts,
  numberedAssets,
  presetMenuTrigger,
  type InstallOpts
} from './helpers';
import { settleAnimations } from './animations';
import { openBulkExport } from './browse';
import { tapCentre } from './touch';
import { ALBUMS, mockLibrary, open } from './touchShell';

const ASSETS = numberedAssets(2);

function exportPreset(
  name: string,
  destination: 'download' | 'immich',
  form: Record<string, unknown> = {}
): Record<string, unknown> {
  return {
    id: `preset-${name.toLowerCase().replace(/\W+/g, '-')}`,
    name,
    destination,
    form,
    created_at: '2024-01-01T00:00:00Z',
    updated_at: '2024-01-01T00:00:00Z'
  };
}

const PRESETS = [
  exportPreset('Archive', 'download', { format: 'jxl', bitDepth: '16', colorSpace: 'displayp3' }),
  exportPreset('Family album', 'immich', {
    resizeMode: 'dimensions',
    albumIds: [ALBUMS[1]?.id]
  }),
  exportPreset('Web 2048', 'download', {
    resizeMode: 'dimensions',
    sharpenMedia: 'screen',
    filenameTemplate: '{name}_web'
  })
];

interface JobBody {
  kind: string;
  asset_ids: string[];
  params: { variants?: { preset: string; params: Record<string, unknown> }[] };
}

function recordJobs(page: Page): JobBody[] {
  const bodies: JobBody[] = [];
  page.on('request', (request: Request) => {
    if (request.method() === 'POST' && request.url().endsWith('/api/jobs')) {
      bodies.push(request.postDataJSON() as JobBody);
    }
  });
  return bodies;
}

function opts(): InstallOpts {
  return { exportPresets: structuredClone(PRESETS), albums: ALBUMS };
}

async function stubShare(page: Page): Promise<void> {
  await page.addInitScript(() => {
    navigator.canShare = () => true;
    navigator.share = async () => {};
  });
}

interface PresetWrite {
  method: string;
  url: string;
  body: Record<string, unknown> | null;
}

function recordPresetWrites(page: Page): PresetWrite[] {
  const writes: PresetWrite[] = [];
  page.on('request', (request: Request) => {
    if (request.method() === 'GET' || !request.url().includes('/api/export-presets')) return;
    writes.push({
      method: request.method(),
      url: new URL(request.url()).pathname,
      body:
        request.method() === 'DELETE' ? null : (request.postDataJSON() as Record<string, unknown>)
    });
  });
  return writes;
}

async function countAnimations(page: Page): Promise<number> {
  return page.evaluate(() => {
    const seen = Reflect.get(window, '__presetAnimations') as { count: number } | undefined;
    if (!seen) {
      const counter = { count: 0 };
      Reflect.set(window, '__presetAnimations', counter);
      const animate = Element.prototype.animate;
      Element.prototype.animate = function (...args: Parameters<Element['animate']>) {
        if (this.closest('[data-popover-content]')) counter.count += 1;
        return animate.apply(this, args);
      };
      return 0;
    }
    const count = seen.count;
    seen.count = 0;
    return count;
  });
}

async function openEditorPresets(page: Page): Promise<Locator> {
  await gotoAsset(page);
  await page.getByRole('tab', { name: 'Export', exact: true }).click();
  await presetMenuTrigger(page).click();
  return page.getByRole('list', { name: 'Export presets' });
}

test('the preset menu sums up each preset and exports several from the photo', async ({ page }) => {
  await installMocks(page, opts());
  const jobs = recordJobs(page);
  const list = await openEditorPresets(page);

  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: No preset');
  await expect(list.getByRole('listitem')).toHaveCount(4);
  await expect(list.getByRole('listitem').nth(0)).toContainText('No preset');
  await expect(list.getByRole('listitem').nth(1)).toContainText(
    'JPEG XL 16-bit · Full size · Display P3'
  );
  await expect(list.getByRole('listitem').nth(2)).toContainText(
    'JPEG 90 · to Immich, Family · 2048 × 2048'
  );
  await expect(list.getByRole('checkbox')).toHaveCount(0);
  await expect(list.getByRole('img')).toHaveCount(0);

  await countAnimations(page);
  await page.getByRole('button', { name: 'Export with several presets' }).click();
  await expect(page.getByRole('button', { name: 'Back to presets' })).toBeFocused();
  expect(await countAnimations(page)).toBeGreaterThan(0);
  await expect(page.getByRole('button', { name: 'Export with several presets' })).toHaveCount(0);
  await list.getByText('Family album', { exact: true }).click();
  await expect(list.getByRole('checkbox', { name: 'Export with Family album' })).toBeChecked();
  await list.getByRole('checkbox', { name: 'Export with Web 2048' }).click();
  await list.getByRole('checkbox', { name: 'Export with Archive' }).click();
  await expect(page.getByText('3 selected', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Clear' }).click();
  await expect(page.getByRole('button', { name: /^Export with \d presets?$/ })).toHaveCount(0);

  await page.getByRole('button', { name: 'Back to presets' }).click();
  await expect(page.getByRole('button', { name: 'Export with several presets' })).toBeFocused();
  expect(await countAnimations(page)).toBeGreaterThan(0);
  await expect(list.getByRole('checkbox')).toHaveCount(0);
  await page.getByRole('button', { name: 'Export with several presets' }).click();
  await list.getByRole('checkbox', { name: 'Export with Web 2048' }).click();
  await list.getByRole('checkbox', { name: 'Export with Archive' }).click();
  await expect(page.getByText('2 selected', { exact: true })).toBeVisible();
  await list.getByRole('checkbox', { name: 'Export with Family album' }).click();
  await page.getByRole('button', { name: 'Export with 3 presets' }).click();

  await expect(jobToasts(page).first()).toBeVisible();
  await expect(jobsPanel(page)).toHaveCount(0);
  await expect(list).toBeHidden();
  expect(jobs.map((job) => [job.kind, job.asset_ids])).toEqual([
    ['download_zip', [ASSET_ID]],
    ['export_immich', [ASSET_ID]]
  ]);
  const [zip, upload] = jobs;
  expect(
    zip?.params.variants?.map((v) => [v.preset, v.params.format, v.params.filename_template])
  ).toEqual([
    ['Archive', 'jxl', '{name}_{preset}'],
    ['Web 2048', 'jpeg', '{name}_web']
  ]);
  expect(upload?.params.variants?.map((v) => [v.preset, v.params.album_ids])).toEqual([
    ['Family album', [ALBUMS[1]?.id]]
  ]);
});

test('picking a preset names it and an edit offers update or revert', async ({ page }) => {
  await installMocks(page, opts());
  const writes = recordPresetWrites(page);
  const list = await openEditorPresets(page);

  await list.getByRole('button', { name: 'Web 2048', exact: true }).click();
  await expect(list).toBeHidden();
  const trigger = presetMenuTrigger(page);
  await expect(trigger).toHaveAccessibleName('Export preset: Web 2048');
  await expect(page.getByRole('radio', { name: 'Download' })).toBeChecked();

  await page.getByRole('radio', { name: 'To Immich' }).click();
  await expect(trigger).toHaveAccessibleName('Export preset: Web 2048, Edited');
  await trigger.click();
  const changes = page.getByRole('group', { name: 'Changes to Web 2048' });
  await expect(list.getByRole('button', { name: 'Web 2048', exact: true })).toHaveAttribute(
    'aria-current',
    'true'
  );
  await countAnimations(page);
  await changes.getByRole('button', { name: 'Revert to Web 2048' }).click();
  await expect(changes).toBeHidden();
  expect(await countAnimations(page)).toBeGreaterThan(0);
  await expect(list.getByRole('button', { name: 'Web 2048', exact: true })).toBeFocused();
  await expect(page.getByRole('radio', { name: 'Download' })).toBeChecked();
  await expect(trigger).toHaveAccessibleName('Export preset: Web 2048');

  await page.keyboard.press('Escape');
  await page.getByRole('radio', { name: 'To Immich' }).click();
  await trigger.click();
  await changes.getByRole('button', { name: 'Update preset Web 2048' }).click();
  await expect(changes).toBeHidden();
  await expect(list.getByRole('button', { name: 'Web 2048', exact: true })).toBeFocused();
  await expect(trigger).toHaveAccessibleName('Export preset: Web 2048');
  expect(
    writes.map(({ method, url, body }) => [method, url, body?.name, body?.destination])
  ).toEqual([['PUT', '/api/export-presets/preset-web-2048', 'Web 2048', 'immich']]);
});

test('save as new refuses a taken name and becomes the current preset', async ({ page }) => {
  await installMocks(page, opts());
  const writes = recordPresetWrites(page);
  await openEditorPresets(page);

  await page.getByRole('button', { name: 'Save as new preset…' }).click();
  const name = page.getByRole('textbox', { name: 'New preset name' });
  await expect(name).toBeFocused();
  await name.fill('  archive ');
  await expect(page.getByText('You already have a preset called archive')).toBeVisible();
  await expect(name).toHaveAttribute('aria-invalid', 'true');
  await expect(page.getByRole('button', { name: 'Save name' })).toBeDisabled();
  await name.press('Enter');
  expect(writes).toEqual([]);

  await name.fill('x'.repeat(90));
  await expect(name).toHaveValue('x'.repeat(80));
  await name.fill('Upload');
  await expect(page.getByText(/You already have a preset/)).toBeHidden();
  await name.press('Enter');
  await expect(page.getByRole('button', { name: 'Save as new preset…' })).toBeFocused();
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: Upload');
  expect(writes.map(({ method, body }) => [method, body?.name, body?.destination])).toEqual([
    ['POST', 'Upload', 'download']
  ]);
  await expect(page.getByRole('list', { name: 'Export presets' }).getByRole('listitem')).toHaveText(
    [/No preset/, /Archive/, /Family album/, /Upload/, /Web 2048/]
  );
});

test('the row menu renames and deletes a preset', async ({ page }) => {
  await installMocks(page, opts());
  const writes = recordPresetWrites(page);
  const list = await openEditorPresets(page);
  await list.getByRole('button', { name: 'Archive', exact: true }).click();
  await presetMenuTrigger(page).click();

  await list.getByRole('button', { name: 'Actions for Archive' }).click();
  await page.getByRole('button', { name: 'Rename', exact: true }).click();
  const name = list.getByRole('textbox', { name: 'Preset name' });
  await expect(name).toBeFocused();
  await expect(name).toHaveValue('Archive');
  await name.fill('web 2048');
  await expect(list.getByText('You already have a preset called web 2048')).toBeVisible();
  await name.fill('Archive 16-bit');
  await name.press('Enter');
  await expect(list.getByRole('button', { name: 'Archive 16-bit', exact: true })).toBeFocused();
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: Archive 16-bit');

  await list.getByRole('button', { name: 'Actions for Archive 16-bit' }).click();
  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  const confirm = page.getByRole('button', { name: 'Confirm delete Archive 16-bit' });
  await expect(confirm).toBeFocused();
  await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Delete', exact: true })).toBeFocused();
  await page.route(
    '**/api/export-presets/preset-archive',
    (route) => route.fulfill({ status: 500, json: { message: 'disk full' } }),
    { times: 1 }
  );
  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await confirm.click();
  const actions = list.getByRole('button', { name: 'Actions for Archive 16-bit' });
  await expect(actions).toBeFocused();
  await expect(list.getByRole('listitem')).toHaveCount(4);

  await actions.click();
  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await confirm.click();
  await expect(list.getByRole('listitem')).toHaveCount(3);
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: No preset');
  expect(writes.map(({ method, url, body }) => [method, url, body?.name])).toEqual([
    ['PUT', '/api/export-presets/preset-archive', 'Archive 16-bit'],
    ['DELETE', '/api/export-presets/preset-archive', undefined],
    ['DELETE', '/api/export-presets/preset-archive', undefined]
  ]);
});

test('a preset that replaces ticks Replace original and saves the change', async ({ page }) => {
  const swap = { ...exportPreset('Swap', 'immich'), replace_original: true };
  await installMocks(page, { exportPresets: [...structuredClone(PRESETS), swap], albums: ALBUMS });
  const writes = recordPresetWrites(page);
  const list = await openEditorPresets(page);

  await expect(list.getByRole('listitem').filter({ hasText: 'Swap' })).toContainText(
    'Replaces original · JPEG 90 · to Immich'
  );
  await list.getByRole('button', { name: 'Swap', exact: true }).click();
  const panel = page.getByRole('tabpanel');
  const replace = panel.getByRole('checkbox', { name: 'Replace original' });
  await expect(replace).toBeChecked();
  await expect(panel.getByRole('button', { name: /Replace original in Immich/ })).toBeVisible();
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: Swap');

  await replace.click();
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: Swap, Edited');
  await expect(panel.getByRole('button', { name: /Upload JPEG to Immich/ })).toBeVisible();
  await presetMenuTrigger(page).click();
  await page.getByRole('button', { name: 'Update preset Swap' }).click();
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: Swap');
  expect(writes.map(({ method, body }) => [method, body?.name, body?.replace_original])).toEqual([
    ['PUT', 'Swap', false]
  ]);
});

test('a preset that replaces runs alone among ticked Immich presets', async ({ page }) => {
  const swap = { ...exportPreset('Swap', 'immich'), replace_original: true };
  await installMocks(page, {
    exportPresets: [...structuredClone(PRESETS), swap],
    albums: ALBUMS,
    assets: ASSETS
  });
  await page.goto('/photos');
  const select = page.getByRole('button', { name: 'Select', exact: true });
  await select.nth(0).click();
  await select.nth(0).click();
  const dialog = await openBulkExport(page);
  await presetMenuTrigger(dialog).click();
  await page.getByRole('button', { name: 'Export with several presets' }).click();
  const list = page.getByRole('list', { name: 'Export presets' });
  await list.getByRole('checkbox', { name: 'Export with Swap' }).click();
  await list.getByRole('checkbox', { name: 'Export with Web 2048' }).click();
  await expect(page.getByRole('button', { name: 'Export with 2 presets' })).toBeEnabled();
  await list.getByRole('checkbox', { name: 'Export with Family album' }).click();
  await expect(page.getByText('Swap replaces the original, so it runs alone')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Export with 3 presets' })).toBeDisabled();
});

test('the default preset opens every export window', async ({ page }) => {
  await installMocks(page, { ...opts(), assets: ASSETS });
  const writes = recordPresetWrites(page);
  const list = await openEditorPresets(page);

  await list.getByRole('button', { name: 'Actions for Family album' }).click();
  await page.getByRole('button', { name: 'Set as default' }).click();
  const family = list.getByRole('listitem').filter({ hasText: 'Family album' });
  await expect(family.getByText('Default', { exact: true })).toBeVisible();
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: No preset');
  expect(writes).toEqual([
    { method: 'PUT', url: '/api/export-presets/default', body: { id: 'preset-family-album' } }
  ]);
  await page.keyboard.press('Escape');

  await gotoAsset(page);
  await page.getByRole('tab', { name: 'Export', exact: true }).click();
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: Family album');
  await expect(page.getByRole('radio', { name: 'To Immich' })).toBeChecked();
  await page.getByRole('radio', { name: 'Download' }).click();
  await page.getByRole('tab', { name: 'Develop', exact: true }).click();
  await page.getByRole('tab', { name: 'Export', exact: true }).click();
  await expect(page.getByRole('radio', { name: 'Download' })).toBeChecked();
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: Family album, Edited');

  await page.goto('/photos');
  const select = page.getByRole('button', { name: 'Select', exact: true });
  await select.nth(0).click();
  const dialog = await openBulkExport(page);
  await expect(presetMenuTrigger(dialog)).toHaveAccessibleName('Export preset: Family album');

  await presetMenuTrigger(dialog).click();
  await list.getByRole('button', { name: 'Actions for Family album' }).click();
  await page.getByRole('button', { name: 'Remove as default' }).click();
  await expect(family.getByText('Default', { exact: true })).toHaveCount(0);
  expect(writes.at(-1)).toEqual({
    method: 'PUT',
    url: '/api/export-presets/default',
    body: { id: null }
  });

  await page.keyboard.press('Escape');
  await dialog.getByRole('button', { name: 'Close export' }).click();
  await expect(dialog).toBeHidden();
  const reopened = await openBulkExport(page);
  await expect(presetMenuTrigger(reopened)).toHaveAccessibleName('Export preset: No preset');
  await expect(reopened.getByRole('radio', { name: 'Download' })).toBeChecked();
});

test('without a default each window opens on the app defaults, and No preset deselects', async ({
  page
}) => {
  await installMocks(page, opts());
  const list = await openEditorPresets(page);
  const none = list.getByRole('button', { name: 'No preset', exact: true });
  await expect(none).toHaveAttribute('aria-current', 'true');
  await expect(none).toHaveAccessibleDescription('App default settings');
  await list.getByRole('button', { name: 'Family album', exact: true }).click();
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: Family album');
  await expect(page.getByRole('radio', { name: 'To Immich' })).toBeChecked();

  await page.reload();
  await page.getByRole('tab', { name: 'Export', exact: true }).click();
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: No preset');
  await expect(page.getByRole('radio', { name: 'Download' })).toBeChecked();

  await presetMenuTrigger(page).click();
  await list.getByRole('button', { name: 'Family album', exact: true }).click();
  await expect(page.getByRole('radio', { name: 'To Immich' })).toBeChecked();
  await presetMenuTrigger(page).click();
  await expect(list.getByRole('button', { name: 'Family album', exact: true })).toHaveAttribute(
    'aria-current',
    'true'
  );
  await none.click();
  await expect(presetMenuTrigger(page)).toHaveAccessibleName('Export preset: No preset');
  await expect(page.getByRole('radio', { name: 'Download' })).toBeChecked();
});

test('a default preset with Replace original opens ticked and names the run', async ({ page }) => {
  const swap = { ...exportPreset('Swap', 'immich'), replace_original: true, is_default: true };
  await installMocks(page, {
    exportPresets: [...structuredClone(PRESETS), swap],
    albums: ALBUMS,
    assets: ASSETS
  });
  await page.goto('/photos');
  const select = page.getByRole('button', { name: 'Select', exact: true });
  await select.nth(0).click();
  await select.nth(0).click();
  const dialog = await openBulkExport(page);
  await expect(presetMenuTrigger(dialog)).toHaveAccessibleName('Export preset: Swap');
  await expect(dialog.getByRole('checkbox', { name: 'Replace original' })).toBeChecked();
  await expect(dialog.getByRole('button', { name: 'Replace 2 originals in Immich' })).toBeVisible();
});

test('the bulk export panel keeps presets in the menu and exports them from it', async ({
  page
}) => {
  await installMocks(page, { ...opts(), assets: ASSETS });
  const jobs = recordJobs(page);
  await page.goto('/photos');
  const select = page.getByRole('button', { name: 'Select', exact: true });
  await select.nth(0).click();
  await select.nth(0).click();
  const dialog = await openBulkExport(page);

  await expect(page.getByRole('checkbox', { name: 'Export with Family album' })).toHaveCount(0);
  await expect(dialog.getByRole('heading', { name: 'Settings', exact: true })).toHaveCount(0);
  await expect(dialog.getByText('2 photos · ZIP', { exact: true })).toBeVisible();

  const trigger = presetMenuTrigger(dialog);
  await settleAnimations(page);
  const below = await dialog.getByRole('radiogroup', { name: 'Export destination' }).boundingBox();
  const box = await trigger.boundingBox();
  expect((box?.y ?? 0) + (box?.height ?? 0)).toBeLessThanOrEqual(below?.y ?? 0);
  expect(Math.abs((box?.x ?? 0) - (below?.x ?? 0))).toBeLessThan(1);
  expect(Math.abs((box?.width ?? 0) - (below?.width ?? 0))).toBeLessThan(1);
  await trigger.click();
  const list = page.getByRole('list', { name: 'Export presets' });
  await page.getByRole('button', { name: 'Export with several presets' }).click();
  await list.getByRole('checkbox', { name: 'Export with Family album' }).click();
  await list.getByRole('checkbox', { name: 'Export with Web 2048' }).click();
  await expect(page.getByText('2 selected · runs as 2 jobs')).toBeVisible();
  await expect(list.getByText(/Save only/)).toHaveCount(0);

  await trigger.click();
  await expect(list).toBeHidden();
  await expect(dialog.getByRole('radio', { name: 'Download', exact: true })).toBeChecked();
  await expect(dialog.getByText('2 photos · ZIP', { exact: true })).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Download 2 as JPEG ZIP' })).toBeEnabled();

  await trigger.click();
  await expect(list.getByRole('checkbox', { name: 'Export with Web 2048' })).toBeChecked();
  await page.getByRole('button', { name: 'Export with 2 presets' }).click();

  await expect(dialog).toBeHidden();
  await expect(jobToasts(page).first()).toBeVisible();
  await expect(jobsPanel(page)).toHaveCount(0);
  expect(jobs.map((job) => [job.kind, job.asset_ids.length])).toEqual([
    ['download_zip', 2],
    ['export_immich', 2]
  ]);
  expect(jobs.map((job) => job.params.variants?.map((v) => v.preset))).toEqual([
    ['Web 2048'],
    ['Family album']
  ]);
});

test('the bulk form ignores ticked presets', async ({ page }) => {
  await installMocks(page, { ...opts(), assets: ASSETS });
  const jobs = recordJobs(page);
  await page.goto('/photos');
  const select = page.getByRole('button', { name: 'Select', exact: true });
  await select.nth(0).click();
  await select.nth(0).click();
  const dialog = await openBulkExport(page);

  const trigger = presetMenuTrigger(dialog);
  await trigger.click();
  await page.getByRole('button', { name: 'Export with several presets' }).click();
  await page.getByRole('checkbox', { name: 'Export with Family album' }).click();
  await trigger.click();
  await dialog.getByRole('button', { name: 'Download 2 as JPEG ZIP' }).click();

  await expect(dialog).toBeHidden();
  expect(jobs.map((job) => [job.kind, job.params.variants])).toEqual([['download_zip', undefined]]);
});

for (const device of ['phone', 'tablet'] as const) {
  test.describe(`touch presets on a ${device}`, { tag: ['@touch', `@${device}`] }, () => {
    test('the preset sheet ticks presets, flags save-only formats and exports', async ({
      page
    }) => {
      await stubShare(page);
      await mockLibrary(page, opts());
      const jobs = recordJobs(page);
      await page.goto(`/assets/${ASSET_ID}`);
      await page.getByRole('button', { name: 'Share', exact: true }).tap();
      const sheet = page.getByRole('dialog', { name: 'Export', exact: true });
      await presetMenuTrigger(sheet).tap();

      const presets = page.getByRole('dialog', { name: 'Export presets' });
      await expect(presets).toBeVisible();
      const archive = presets.getByRole('listitem').filter({ hasText: 'Archive' });
      await expect(archive.getByText('Save only')).toBeVisible();
      await expect(presets.getByText(/can't be shared/)).toHaveCount(0);
      await presets.getByRole('button', { name: 'Export with several presets' }).tap();

      await presets
        .getByRole('list', { name: 'Export presets' })
        .getByText('Web 2048', { exact: true })
        .tap();
      await expect(presets.getByRole('checkbox', { name: 'Export with Web 2048' })).toBeChecked();
      await presets.getByRole('checkbox', { name: 'Export with Archive' }).tap();
      await expect(presets.getByText('2 selected', { exact: true })).toBeVisible();
      await presets.getByRole('button', { name: 'Export with 2 presets' }).tap();
      await expect(jobToasts(page).first()).toBeVisible();
      await expect(jobsPanel(page)).toHaveCount(0);
      expect(jobs.map((job) => job.params.variants?.map((v) => v.preset))).toEqual([
        ['Archive', 'Web 2048']
      ]);
    });

    test('the preset sheet picks a preset and renames one from its actions', async ({ page }) => {
      await mockLibrary(page, opts());
      await page.goto(`/assets/${ASSET_ID}`);
      await page.getByRole('button', { name: 'Share', exact: true }).tap();
      const sheet = page.getByRole('dialog', { name: 'Export', exact: true });
      const trigger = presetMenuTrigger(sheet);
      await trigger.tap();
      const presets = page.getByRole('dialog', { name: 'Export presets' });
      await presets.getByRole('button', { name: 'Web 2048', exact: true }).tap();
      await expect(presets).toBeHidden();
      await expect(trigger).toHaveAccessibleName('Export preset: Web 2048');

      await trigger.tap();
      await presets.getByRole('button', { name: 'Actions for Archive' }).tap();
      const actions = page.getByRole('dialog', { name: 'Archive' });
      await actions.getByRole('button', { name: 'Rename' }).tap();
      await expect(actions).toBeHidden();
      const name = presets.getByRole('textbox', { name: 'Preset name' });
      await expect(name).toBeFocused();
      await name.fill('Archive 16-bit');
      await presets.getByRole('button', { name: 'Save', exact: true }).tap();
      await expect(
        presets.getByRole('button', { name: 'Archive 16-bit', exact: true })
      ).toBeVisible();
      await expect(trigger).toHaveAccessibleName('Export preset: Web 2048');
    });

    test('the preset sheet sets a default that the next sheet opens on', async ({ page }) => {
      await mockLibrary(page, opts());
      await page.goto(`/assets/${ASSET_ID}`);
      await page.getByRole('button', { name: 'Share', exact: true }).tap();
      const sheet = page.getByRole('dialog', { name: 'Export', exact: true });
      await presetMenuTrigger(sheet).tap();
      const presets = page.getByRole('dialog', { name: 'Export presets' });
      await presets.getByRole('button', { name: 'Actions for Web 2048' }).tap();
      await page
        .getByRole('dialog', { name: 'Web 2048' })
        .getByRole('button', { name: 'Set as default' })
        .tap();
      await expect(
        presets
          .getByRole('listitem')
          .filter({ hasText: 'Web 2048' })
          .getByText('Default', { exact: true })
      ).toBeVisible();
      await presets.getByRole('button', { name: 'Done' }).tap();
      await expect(presetMenuTrigger(sheet)).toHaveAccessibleName('Export preset: No preset');

      await page.reload();
      await page.getByRole('button', { name: 'Share', exact: true }).tap();
      await expect(presetMenuTrigger(sheet)).toHaveAccessibleName('Export preset: Web 2048');
    });

    test('one ticked preset saves the file directly without a job', async ({ page }) => {
      await stubShare(page);
      await mockLibrary(page, opts());
      const jobs = recordJobs(page);
      await page.goto(`/assets/${ASSET_ID}`);
      await page.getByRole('button', { name: 'Share', exact: true }).tap();
      const sheet = page.getByRole('dialog', { name: 'Export', exact: true });
      await presetMenuTrigger(sheet).tap();

      const presets = page.getByRole('dialog', { name: 'Export presets' });
      await presets.getByRole('button', { name: 'Export with several presets' }).tap();
      await presets.getByRole('checkbox', { name: 'Export with Web 2048' }).tap();
      await expect(presets.getByText(/runs as/)).toHaveCount(0);
      const download = page.waitForEvent('download');
      await presets.getByRole('button', { name: 'Export with 1 preset' }).tap();
      await expect(presets).toBeHidden();
      expect((await download).suggestedFilename()).toBe('IMG_0001_edit.jpg');
      await expect(sheet.getByText('Saved', { exact: true }).first()).toBeVisible();
      await expect(sheet.getByRole('group', { name: 'Exported file' })).toContainText(
        '2048 × 1365'
      );
      expect(jobs).toEqual([]);
    });

    test('the sheet folds the file sections for both destinations', async ({ page }) => {
      await mockLibrary(page, opts());
      await page.goto(`/assets/${ASSET_ID}`);
      await page.getByRole('button', { name: 'Share', exact: true }).tap();
      const sheet = page.getByRole('dialog', { name: 'Export', exact: true });
      for (const destination of ['Device', 'Immich']) {
        await sheet.getByRole('radio', { name: destination }).tap();
        await expect(sheet.getByRole('combobox', { name: 'Format' })).toHaveCount(0);
        for (const title of ['File', 'Size', 'Watermark', 'Name']) {
          await expect(sheet.getByRole('button', { name: new RegExp(`^${title}`) })).toBeVisible();
        }
      }
      await expect(sheet.getByRole('region', { name: 'Immich' })).toBeVisible();
      await sheet.getByRole('button', { name: /^File/ }).tap();
      await expect(sheet.getByRole('combobox', { name: 'Format' })).toBeVisible();
    });

    test('a batch export keeps presets in a menu sheet and says it saves a ZIP', async ({
      page
    }) => {
      await stubShare(page);
      const jobs = recordJobs(page);
      await open(page, '/photos', { ...opts(), assets: ASSETS });
      await page.getByRole('button', { name: 'Select photos' }).tap();
      for (const asset of ASSETS) {
        await tapCentre(page, page.locator(`[data-name="${asset.originalFileName}"]`));
      }
      await page
        .getByRole('toolbar', { name: 'Selection actions' })
        .getByRole('button', { name: 'Export' })
        .tap();
      const sheet = page.getByRole('dialog', { name: 'Export 2 photos' });
      await expect(
        sheet.getByText('Saves one ZIP instead of sharing.', { exact: false })
      ).toBeVisible();
      await expect(sheet.getByRole('combobox', { name: 'Format' })).toHaveCount(0);
      await expect(page.getByRole('checkbox', { name: 'Export with Family album' })).toHaveCount(0);

      const trigger = presetMenuTrigger(sheet);
      await settleAnimations(page);
      expect((await trigger.boundingBox())?.height ?? 0).toBeGreaterThanOrEqual(44);
      await trigger.tap();
      const presets = page.getByRole('dialog', { name: 'Export presets' });
      await expect(presets).toBeVisible();
      await expect(presets.getByText('Save only')).toHaveCount(0);
      await presets.getByRole('button', { name: 'Export with several presets' }).tap();
      await presets.getByRole('checkbox', { name: 'Export with Family album' }).tap();
      await presets.getByRole('button', { name: 'Export with 1 preset' }).tap();

      await expect(presets).toBeHidden();
      await expect(jobToasts(page)).toHaveCount(1);
      await expect(jobsPanel(page)).toHaveCount(0);
      expect(jobs.map((job) => [job.kind, job.params.variants?.map((v) => v.preset)])).toEqual([
        ['export_immich', ['Family album']]
      ]);
    });
  });
}
