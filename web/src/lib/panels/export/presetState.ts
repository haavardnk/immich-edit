import type { ExportPreset } from '#lib/api/exportPresets.ts';
import { sameValue } from '#lib/utils/sameValue.ts';
import {
  pruneLibraryIds,
  restoreExportForm,
  type Destination,
  type ExportFormValues
} from '#lib/panels/export/settings.ts';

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
