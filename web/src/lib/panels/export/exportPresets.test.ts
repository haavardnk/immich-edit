import type { ExportPreset } from '#lib/api/exportPresets.ts';
import { defaultExportForm } from '#lib/panels/export/settings.ts';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const api = vi.hoisted(() => ({
  listExportPresets: vi.fn<() => Promise<ExportPreset[]>>(),
  setDefaultExportPreset: vi.fn<(id: string | null) => Promise<void>>()
}));

vi.mock('#lib/api/exportPresets.ts', () => ({
  listExportPresets: api.listExportPresets,
  setDefaultExportPreset: api.setDefaultExportPreset,
  createExportPreset: vi.fn(),
  updateExportPreset: vi.fn(),
  deleteExportPreset: vi.fn()
}));

function preset(id: string, patch: Partial<ExportPreset> = {}): ExportPreset {
  return {
    id,
    name: id,
    form: { format: 'png' },
    destination: 'immich',
    replace_original: true,
    is_default: false,
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
    ...patch
  };
}

async function load() {
  vi.resetModules();
  const { exportPresets } = await import('#lib/panels/export/exportPresets.svelte.ts');
  const { exportSettings } = await import('#lib/panels/export/exportSettings.svelte.ts');
  return { exportPresets, exportSettings };
}

beforeEach(() => {
  api.listExportPresets.mockReset();
  api.setDefaultExportPreset.mockReset();
});

describe('opening an export window', () => {
  it('starts from the default preset once presets load', async () => {
    api.listExportPresets.mockResolvedValue([preset('web'), preset('swap', { is_default: true })]);
    const { exportPresets, exportSettings } = await load();
    const target = { replaceOriginal: false };

    void exportPresets.openWindow(target);
    await vi.waitFor(() => expect(exportSettings.presetId).toBe('swap'));
    expect(exportSettings.form.format).toBe('png');
    expect(exportSettings.destination).toBe('immich');
    expect(target.replaceOriginal).toBe(true);
  });

  it('keeps a form the user changed before presets loaded', async () => {
    let resolve: (presets: ExportPreset[]) => void = () => {};
    api.listExportPresets.mockReturnValue(new Promise((done) => (resolve = done)));
    const { exportPresets, exportSettings } = await load();
    const target = { replaceOriginal: false };

    void exportPresets.openWindow(target);
    exportSettings.form.quality = 55;
    resolve([preset('swap', { is_default: true })]);
    await vi.waitFor(() => expect(exportPresets.loaded).toBe(true));
    expect(exportSettings.presetId).toBeNull();
    expect(target.replaceOriginal).toBe(false);
  });

  it('applies the default at once when presets are already loaded', async () => {
    api.listExportPresets.mockResolvedValue([preset('swap', { is_default: true })]);
    const { exportPresets, exportSettings } = await load();
    await exportPresets.ensure();
    exportSettings.form.quality = 55;
    const target = { replaceOriginal: false };

    void exportPresets.openWindow(target);
    expect(exportSettings.presetId).toBe('swap');
    expect(exportSettings.form.quality).toBe(90);
    expect(target.replaceOriginal).toBe(true);
  });

  it('reports a failed load so the window can try again', async () => {
    api.listExportPresets.mockRejectedValueOnce(new Error('offline'));
    api.listExportPresets.mockResolvedValue([preset('swap', { is_default: true })]);
    const { exportPresets, exportSettings } = await load();
    const target = { replaceOriginal: false };

    expect(await exportPresets.openWindow(target)).toBe(false);
    expect(exportSettings.presetId).toBeNull();
    expect(await exportPresets.openWindow(target)).toBe(true);
    expect(exportSettings.presetId).toBe('swap');
  });

  it('opens on the app defaults without a default preset', async () => {
    api.listExportPresets.mockResolvedValue([preset('web')]);
    const { exportPresets, exportSettings } = await load();
    await exportPresets.ensure();
    const [web] = exportPresets.presets;
    const target = { replaceOriginal: false };
    if (web) exportPresets.apply(web, target);
    exportSettings.form.quality = 55;

    void exportPresets.openWindow(target);
    expect(exportSettings.presetId).toBeNull();
    expect(exportSettings.form).toEqual(defaultExportForm());
    expect(exportSettings.destination).toBe('download');
    expect(target.replaceOriginal).toBe(false);
  });
});

describe('deselecting', () => {
  it('goes back to the app defaults with no preset', async () => {
    api.listExportPresets.mockResolvedValue([preset('swap')]);
    const { exportPresets, exportSettings } = await load();
    await exportPresets.ensure();
    const [swap] = exportPresets.presets;
    const target = { replaceOriginal: false };
    if (swap) exportPresets.apply(swap, target);
    expect(target.replaceOriginal).toBe(true);

    exportPresets.deselect(target);
    expect(exportPresets.current).toBeNull();
    expect(exportSettings.form).toEqual(defaultExportForm());
    expect(exportSettings.destination).toBe('download');
    expect(target.replaceOriginal).toBe(false);
  });
});

describe('setting the default', () => {
  it('moves the default to one preset and clears it', async () => {
    api.listExportPresets.mockResolvedValue([preset('web', { is_default: true }), preset('swap')]);
    api.setDefaultExportPreset.mockResolvedValue();
    const { exportPresets } = await load();
    await exportPresets.ensure();
    const [, swap] = exportPresets.presets;

    await exportPresets.setDefault(swap ?? null);
    expect(api.setDefaultExportPreset).toHaveBeenCalledWith('swap');
    expect(exportPresets.defaultPreset?.id).toBe('swap');
    expect(exportPresets.presets.filter((p) => p.is_default)).toHaveLength(1);

    await exportPresets.setDefault(null);
    expect(api.setDefaultExportPreset).toHaveBeenLastCalledWith(null);
    expect(exportPresets.defaultPreset).toBeNull();
  });

  it('sends each change after the one before, so the last click wins', async () => {
    api.listExportPresets.mockResolvedValue([preset('web'), preset('swap')]);
    const sent: (string | null)[] = [];
    const settle: (() => void)[] = [];
    api.setDefaultExportPreset.mockImplementation((id) => {
      sent.push(id);
      return new Promise((done) => settle.push(done));
    });
    const { exportPresets } = await load();
    await exportPresets.ensure();
    const [web, swap] = exportPresets.presets;

    const first = exportPresets.setDefault(web ?? null);
    const second = exportPresets.setDefault(swap ?? null);
    await vi.waitFor(() => expect(sent).toEqual(['web']));
    settle[0]?.();
    await vi.waitFor(() => expect(sent).toEqual(['web', 'swap']));
    expect(exportPresets.defaultPreset?.id).toBe('web');
    settle[1]?.();
    await Promise.all([first, second]);
    expect(exportPresets.defaultPreset?.id).toBe('swap');
  });
});

describe('applying a preset', () => {
  it('never ticks Replace original for a download preset', async () => {
    api.listExportPresets.mockResolvedValue([]);
    const { exportPresets, exportSettings } = await load();
    const target = { replaceOriginal: true };

    exportPresets.apply(preset('files', { destination: 'download' }), target);
    expect(exportSettings.destination).toBe('download');
    expect(target.replaceOriginal).toBe(false);
  });
});
