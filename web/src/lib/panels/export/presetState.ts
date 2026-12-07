import type { ExportPreset } from '#lib/api/exportPresets.ts';
import { sameValue } from '#lib/utils/sameValue.ts';
import {
  pruneLibraryIds,
  restoreExportForm,
  type Destination,
  type ExportFormValues
} from '#lib/panels/export/settings.ts';

export const MAX_PRESET_NAME = 80;

export function appliedForm(preset: ExportPreset): ExportFormValues {
  const form = restoreExportForm(preset.form);
  pruneLibraryIds(form);
  return form;
}

function shownSettings(form: ExportFormValues): Omit<ExportFormValues, 'qualities'> {
  const copy = { ...form, albumIds: [...form.albumIds], tagIds: [...form.tagIds] };
  pruneLibraryIds(copy);
  const { qualities: _qualities, ...shown } = copy;
  return shown;
}

export function presetEdited(
  preset: ExportPreset,
  form: ExportFormValues,
  destination: Destination,
  replaceOriginal: boolean
): boolean {
  return (
    preset.destination !== destination ||
    (destination === 'immich' && preset.replace_original !== replaceOriginal) ||
    !sameValue(shownSettings(appliedForm(preset)), shownSettings(form))
  );
}

export function replaceToSave(
  preset: ExportPreset | null,
  replaceOriginal: boolean,
  replaceAllowed: boolean
): boolean {
  return replaceAllowed ? replaceOriginal : (preset?.replace_original ?? false);
}

export function presetUsesLibrary(preset: ExportPreset | null): boolean {
  if (!preset) return false;
  const form = restoreExportForm(preset.form);
  return form.albumIds.length > 0 || form.tagIds.length > 0;
}

function nameKey(name: string): string {
  return name.trim().replace(/[A-Z]/g, (letter) => letter.toLowerCase());
}

export function presetNameTaken(
  presets: readonly ExportPreset[],
  name: string,
  except: string | null = null
): boolean {
  const key = nameKey(name);
  return presets.some((preset) => preset.id !== except && nameKey(preset.name) === key);
}

export function takenNameReason(name: string): string {
  return `You already have a preset called ${name.trim()}`;
}

export function sortPresets(presets: readonly ExportPreset[]): ExportPreset[] {
  return [...presets].sort((a, b) => {
    const left = nameKey(a.name);
    const right = nameKey(b.name);
    if (left !== right) return left < right ? -1 : 1;
    return a.created_at < b.created_at ? -1 : a.created_at > b.created_at ? 1 : 0;
  });
}
