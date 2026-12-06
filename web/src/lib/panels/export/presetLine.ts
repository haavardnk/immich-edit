import type { ExportPreset } from '#lib/api/exportPresets.ts';
import {
  albumNames,
  restoreExportForm,
  type ExportFormValues
} from '#lib/panels/export/settings.ts';
import { saveOnly } from '#lib/panels/export/shareFile.ts';
import { presetSummary } from '#lib/panels/export/summary.ts';

export interface PresetLine {
  form: ExportFormValues;
  immich: boolean;
  summary: string;
}

export interface PresetRow {
  preset: ExportPreset;
  summary: string;
  saveOnly: boolean;
}

export function presetLine(preset: ExportPreset): PresetLine {
  const form = restoreExportForm(preset.form);
  const immich = preset.destination === 'immich';
  return {
    form,
    immich,
    summary: presetSummary(form, immich ? { albums: albumNames(form.albumIds) } : null)
  };
}

export function presetRows(presets: readonly ExportPreset[], shareHints: boolean): PresetRow[] {
  return presets.map((preset) => {
    const { form, immich, summary } = presetLine(preset);
    return { preset, summary, saveOnly: shareHints && !immich && saveOnly(form.format) };
  });
}
