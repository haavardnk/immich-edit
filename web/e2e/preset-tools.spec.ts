import { expect, test, type Locator, type Page } from '@playwright/test';
import { editsToManifest } from '../src/lib/edits/manifest';
import { neutralEdits } from '../src/lib/types/edits';
import {
  ASSET_ID,
  ASSET_SUMMARY,
  gotoAsset,
  installMocks,
  NEUTRAL_RECORD,
  openPresetStrip,
  presetAction,
  STORED_PRESET_TOOLS
} from './helpers';
import { exposureManifest } from './snapshotMocks';
import { open } from './touchShell';

const CAMERA_OFF = { dcp: false, white_balance: false, lens: false };

function checkbox(dialog: Locator, name: string): Locator {
  return dialog.getByRole('checkbox', { name, exact: true });
}

async function expectSaveDefaults(dialog: Locator): Promise<void> {
  for (const name of ['Camera Profile', 'White Balance', 'Lens Corrections', 'Masks']) {
    await expect(checkbox(dialog, name)).not.toBeChecked();
  }
  for (const name of ['Tone', 'HSL', 'Lens Blur']) {
    await expect(checkbox(dialog, name)).toBeChecked();
  }
  await expect(checkbox(dialog, 'Retouch')).toHaveCount(0);
  await expect(dialog).toContainText('12 of 15');
}

function nikonPreset(): Record<string, unknown> {
  const edits = neutralEdits();
  edits.basic.exposure_ev = 1;
  edits.color.dcp = { ...edits.color.dcp, mode: 'profile', profile_id: 'nikon-d70' };
  return {
    id: 'preset-nikon',
    name: 'Nikon look',
    group_name: null,
    manifest: editsToManifest(edits),
    tools: { ...STORED_PRESET_TOOLS, dcp: true },
    created_at: '2024-01-01T00:00:00Z',
    updated_at: '2024-01-01T00:00:00Z'
  };
}

async function saveCurrentAsPreset(page: Page): Promise<Locator> {
  await presetAction(page, 'Save current as preset');
  return page.getByRole('dialog', { name: 'Save preset' });
}

test('a new preset leaves out the camera profile, white balance and lens', async ({ page }) => {
  const created: Array<Record<string, unknown>> = [];
  await installMocks(page, { onPresetCreate: (body) => created.push(body) });
  await gotoAsset(page);
  await page.getByRole('slider', { name: 'Exposure' }).fill('1');
  await openPresetStrip(page);

  const dialog = await saveCurrentAsPreset(page);
  await expectSaveDefaults(dialog);
  await dialog.getByRole('textbox', { name: 'Preset name' }).fill('Bright');
  await dialog.getByRole('button', { name: 'Check none' }).click();
  await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeDisabled();
  await checkbox(dialog, 'White Balance').click();
  await checkbox(dialog, 'Tone').click();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();

  await expect(dialog).toBeHidden();
  await expect.poll(() => created.length).toBe(1);
  expect(created[0]?.tools).toMatchObject({ white_balance: true, tone: true, hsl: false });
});

test('editing a preset keeps its tools and hides Last touched', async ({ page }) => {
  const updates: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    presets: [{ ...nikonPreset(), name: 'Warm' }],
    onPresetUpdate: (_id, body) => updates.push(body)
  });
  await gotoAsset(page);
  const strip = await openPresetStrip(page);
  await strip.getByRole('button', { name: 'Apply Warm' }).click({ button: 'right' });
  await page.locator('[data-popover-content]').getByRole('button', { name: 'Edit…' }).click();

  const dialog = page.getByRole('dialog', { name: 'Edit preset' });
  await expect(checkbox(dialog, 'Camera Profile')).toBeChecked();
  await expect(dialog.getByRole('button', { name: /^Last touched/ })).toHaveCount(0);
  await checkbox(dialog, 'Camera Profile').click();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();

  await expect.poll(() => updates.length).toBe(1);
  expect(updates[0]?.tools).toMatchObject({ ...CAMERA_OFF, tone: true });
});

test("a preset made for another camera keeps the photo's camera profile", async ({ page }) => {
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, {
    assets: [{ ...ASSET_SUMMARY, exifInfo: { make: 'SONY', model: 'ILCE-7M4' } }],
    presets: [nikonPreset()],
    dcpProfiles: [
      { id: 'nikon-d70', name: 'D70', camera_model: 'NIKON D70', bundled: true },
      { id: 'sony-a7iv', name: 'A7 IV', camera_model: 'SONY ILCE-7M4', bundled: true }
    ],
    dcpMatch: { id: 'sony-a7iv', name: 'A7 IV', camera_model: 'SONY ILCE-7M4', bundled: true },
    onSave: (body) => saves.push(body)
  });
  await gotoAsset(page);
  const strip = await openPresetStrip(page);
  await strip.getByRole('button', { name: 'Apply Nikon look' }).click();

  await expect(strip).toContainText("Camera profile kept: Nikon look's is for NIKON D70.");
  await expect(page.getByRole('slider', { name: 'Exposure' })).toHaveValue('1');
  await expect.poll(() => saves.length).toBeGreaterThan(0);
  expect(JSON.stringify(saves.at(-1)?.manifest)).not.toContain('nikon-d70');
});

test.describe('save preset on touch', { tag: ['@touch'] }, () => {
  test('the save sheet offers the same tools with the same defaults', async ({ page }) => {
    const created: Array<Record<string, unknown>> = [];
    await open(page, `/assets/${ASSET_ID}`, {
      editRecord: { ...NEUTRAL_RECORD, manifest: exposureManifest(0.5), hash: 'hash-exposure' },
      onPresetCreate: (body) => created.push(body)
    });
    await page
      .getByRole('tablist', { name: 'Editor modes' })
      .getByRole('tab', { name: 'Presets' })
      .tap();
    await page
      .getByRole('region', { name: 'Presets' })
      .getByRole('button', { name: 'Save current as preset' })
      .tap();

    const sheet = page.getByRole('dialog', { name: 'Save preset' });
    await expectSaveDefaults(sheet);
    await sheet.getByRole('textbox', { name: 'Preset name' }).fill('Bright');
    await sheet.getByRole('button', { name: 'Save', exact: true }).tap();

    await expect(sheet).toBeHidden();
    await expect.poll(() => created.length).toBe(1);
    expect(created[0]?.tools).toMatchObject({ ...CAMERA_OFF, tone: true, retouch: false });
  });
});
