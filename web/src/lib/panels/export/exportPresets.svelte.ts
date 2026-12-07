import {
  createExportPreset,
  deleteExportPreset,
  listExportPresets,
  updateExportPreset,
  type ExportPreset,
  type ExportPresetInput
} from '#lib/api/exportPresets.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import { exportSettings } from '#lib/panels/export/exportSettings.svelte.ts';
import type { ReplaceTarget } from '#lib/panels/export/presetExporter.ts';
import { appliedForm, presetEdited, sortPresets } from '#lib/panels/export/presetState.ts';
import { defaultExportForm } from '#lib/panels/export/settings.ts';

class ExportPresetsStore {
  presets = $state<ExportPreset[]>([]);
  loaded = $state(false);

  private loading: Promise<void> | null = null;

  readonly current = $derived(
    this.presets.find((preset) => preset.id === exportSettings.presetId) ?? null
  );

  ensure = (): Promise<void> => {
    this.loading ??= this.load();
    return this.loading;
  };

  private async load(): Promise<void> {
    try {
      this.presets = await listExportPresets();
      this.loaded = true;
    } catch (e) {
      this.loading = null;
      toasts.fail('Failed to load export presets', e);
    }
  }

  edited = (replaceOriginal: boolean): boolean =>
    this.current !== null &&
    presetEdited(this.current, exportSettings.form, exportSettings.destination, replaceOriginal);

  apply = (preset: ExportPreset, target: ReplaceTarget): void => {
    Object.assign(exportSettings.form, appliedForm(preset));
    exportSettings.destination = preset.destination;
    exportSettings.presetId = preset.id;
    target.replaceOriginal = preset.destination === 'immich' && preset.replace_original;
  };

  deselect = (target: ReplaceTarget): void => {
    Object.assign(exportSettings.form, defaultExportForm());
    exportSettings.destination = 'download';
    exportSettings.presetId = null;
    target.replaceOriginal = false;
  };

  create = async (name: string, replaceOriginal: boolean): Promise<boolean> => {
    const saved = await this.write(() =>
      createExportPreset(this.currentInput(name.trim(), replaceOriginal))
    );
    if (!saved) return false;
    exportSettings.presetId = saved.id;
    toasts.push('success', `Saved export preset "${saved.name}"`);
    return true;
  };

  update = async (preset: ExportPreset, replaceOriginal: boolean): Promise<boolean> => {
    const saved = await this.write(() =>
      updateExportPreset(preset.id, this.currentInput(preset.name, replaceOriginal))
    );
    if (!saved) return false;
    toasts.push('success', `Updated export preset "${saved.name}"`);
    return true;
  };

  rename = async (preset: ExportPreset, name: string): Promise<boolean> => {
    const saved = await this.write(() =>
      updateExportPreset(preset.id, {
        name: name.trim(),
        form: preset.form,
        destination: preset.destination,
        replace_original: preset.replace_original
      })
    );
    return saved !== null;
  };

  remove = async (preset: ExportPreset): Promise<boolean> => {
    try {
      await deleteExportPreset(preset.id);
      this.presets = this.presets.filter((p) => p.id !== preset.id);
      if (exportSettings.presetId === preset.id) exportSettings.presetId = null;
      return true;
    } catch (e) {
      toasts.fail('Failed to delete export preset', e);
      return false;
    }
  };

  private currentInput(name: string, replaceOriginal: boolean): ExportPresetInput {
    return {
      name,
      form: $state.snapshot(exportSettings.form) as unknown as Record<string, unknown>,
      destination: exportSettings.destination,
      replace_original: exportSettings.destination === 'immich' && replaceOriginal
    };
  }

  private async write(send: () => Promise<ExportPreset>): Promise<ExportPreset | null> {
    await this.ensure();
    try {
      const saved = await send();
      this.presets = sortPresets([...this.presets.filter((p) => p.id !== saved.id), saved]);
      return saved;
    } catch (e) {
      toasts.fail('Failed to save export preset', e);
      return null;
    }
  }
}

export const exportPresets = new ExportPresetsStore();
