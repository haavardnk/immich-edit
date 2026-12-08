import { expect, test, type Locator, type Page } from '@playwright/test';
import { editsToManifest } from '../src/lib/edits/manifest';
import { neutralEdits } from '../src/lib/types/edits';
import type { EditRecord } from '../src/lib/types/edits';
import {
  ASSET_ID,
  ASSET_SUMMARY,
  gotoAsset,
  installMocks,
  NEUTRAL_RECORD,
  openPresetStrip,
  STORED_PRESET_TOOLS,
  type InstallOpts
} from './helpers';
import { mockLibrary } from './touchShell';

const SONY = 'SONY ILCE-7M4';

function profile(id: string, camera: string, extra: Record<string, unknown> = {}) {
  return {
    id,
    name: id,
    camera_model: camera,
    copyright: null,
    bundled: true,
    retired: false,
    size: 1,
    created_at: '2026-01-01T00:00:00Z',
    replacement: null,
    ...extra
  };
}

const PROFILES = [
  profile('sony-v1', SONY, { retired: true, replacement: 'sony-v2' }),
  profile('sony-v2', SONY),
  profile('nikon-v1', 'NIKON D70', { retired: true })
];

function pickedRecord(id: string): EditRecord {
  const edits = neutralEdits();
  edits.color.dcp = { ...edits.color.dcp, mode: 'profile', profile_id: id };
  return { ...NEUTRAL_RECORD, manifest: editsToManifest(edits), hash: `hash-${id}` };
}

function savedProfile(saves: Array<Record<string, unknown>>): unknown {
  const manifest = saves.at(-1)?.manifest as {
    ops?: Record<string, { profile_id?: string | null }>;
  };
  return manifest?.ops?.dcp_hue_sat?.profile_id ?? null;
}

function mocks(saves: Array<Record<string, unknown>>): InstallOpts {
  return {
    assets: [{ ...ASSET_SUMMARY, exifInfo: { make: 'SONY', model: 'ILCE-7M4' } }],
    previewMeta: { is_raw: true },
    editRecord: pickedRecord('sony-v1'),
    dcpProfiles: PROFILES,
    dcpMatch: PROFILES[1],
    onSave: (body: Record<string, unknown>) => saves.push(body)
  };
}

function retiredNotice(page: Page): Locator {
  return page.locator('[data-dcp-retired]');
}

test('a retired camera profile keeps rendering and offers the newer one', async ({ page }) => {
  const saves: Array<Record<string, unknown>> = [];
  await installMocks(page, mocks(saves));
  await gotoAsset(page);
  await page.getByRole('button', { name: 'Camera Profile', exact: true }).click();

  const trigger = page.getByRole('button', { name: `${SONY} · Retired`, exact: true });
  await expect(trigger).toBeVisible();
  await expect(retiredNotice(page)).toContainText('A newer one for this camera is available.');

  await trigger.click();
  await page.getByRole('combobox', { name: 'Search camera profiles' }).click();
  await expect(page.getByRole('option', { name: SONY })).toHaveCount(2);
  await expect(page.getByRole('option', { name: 'NIKON D70' })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');

  await retiredNotice(page).getByRole('button', { name: 'Use newer' }).click();
  await expect(page.getByRole('button', { name: SONY, exact: true })).toBeVisible();
  await expect(retiredNotice(page)).toHaveCount(0);
  await expect.poll(() => savedProfile(saves)).toBe('sony-v2');
});

test('a preset keeps its retired profile on a photo from that camera', async ({ page }) => {
  const saves: Array<Record<string, unknown>> = [];
  const edits = neutralEdits();
  edits.basic.exposure_ev = 1;
  edits.color.dcp = { ...edits.color.dcp, mode: 'profile', profile_id: 'sony-v1' };
  await installMocks(page, {
    ...mocks(saves),
    editRecord: NEUTRAL_RECORD,
    dcpProfiles: [profile('sony-v1', SONY, { retired: true })],
    dcpMatch: null,
    dcpFitting: ['sony-v1'],
    presets: [
      {
        id: 'preset-sony',
        name: 'Sony look',
        group_name: null,
        manifest: editsToManifest(edits),
        tools: { ...STORED_PRESET_TOOLS, dcp: true },
        created_at: '2026-01-01T00:00:00Z',
        updated_at: '2026-01-01T00:00:00Z'
      }
    ]
  });
  await gotoAsset(page);
  const strip = await openPresetStrip(page);
  await strip.getByRole('button', { name: 'Apply Sony look' }).click();

  await expect(page.getByRole('slider', { name: 'Exposure' })).toHaveValue('1');
  await expect(strip).not.toContainText('Camera profile kept');
  await expect.poll(() => savedProfile(saves)).toBe('sony-v1');
});

test.describe('retired camera profile on touch', { tag: ['@touch'] }, () => {
  test('the camera view offers the newer profile', async ({ page }) => {
    const saves: Array<Record<string, unknown>> = [];
    await mockLibrary(page, mocks(saves));
    await page.goto(`/assets/${ASSET_ID}`);
    await expect(page.getByRole('slider', { name: 'Exposure' })).toBeVisible();
    await page
      .getByRole('tablist', { name: 'Develop groups' })
      .getByRole('tab', { name: 'Profile' })
      .tap();

    await expect(
      page.getByRole('button', { name: `${SONY} · Retired`, exact: true })
    ).toBeVisible();
    await retiredNotice(page).getByRole('button', { name: 'Use newer' }).tap();
    await expect(page.getByRole('button', { name: SONY, exact: true })).toBeVisible();
    await expect(retiredNotice(page)).toHaveCount(0);
    await expect.poll(() => savedProfile(saves)).toBe('sony-v2');
  });
});
