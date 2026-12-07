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
  replaces: boolean;
  summary: string;
}

export interface PresetRow extends Pick<PresetLine, 'replaces' | 'summary'> {
  preset: ExportPreset;
  saveOnly: boolean;
}

export function presetLine(preset: ExportPreset): PresetLine {
  const form = restoreExportForm(preset.form);
  const immich = preset.destination === 'immich';
  const replaces = immich && preset.replace_original;
  return {
    form,
    immich,
    replaces,
    summary: presetSummary(
      form,
      immich ? { albums: albumNames(form.albumIds) } : null,
      replaces ? 2 : 3
    )
  };
}

export function summaryText({
  replaces,
  summary
}: Pick<PresetLine, 'replaces' | 'summary'>): string {
  return replaces ? `Replaces original · ${summary}` : summary;
}

export function presetRows(presets: readonly ExportPreset[], shareHints: boolean): PresetRow[] {
  return presets.map((preset) => {
    const { form, immich, replaces, summary } = presetLine(preset);
    return { preset, replaces, summary, saveOnly: shareHints && !immich && saveOnly(form.format) };
  });
}
