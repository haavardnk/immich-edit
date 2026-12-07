import {
  defaultExportForm,
  type Destination,
  type ExportFormValues
} from '#lib/panels/export/settings.ts';
import { readStored, writeStored } from '#lib/utils/storage.ts';

const STORAGE_KEY = 'immich-edit:exportSettings';

interface PersistedExportSettings {
  saveAutomatically: boolean;
}

class ExportSettingsStore {
  form = $state<ExportFormValues>(defaultExportForm());
  destination = $state<Destination>('download');
  presetId = $state<string | null>(null);
  saveAutomatically = $state(false);

  constructor() {
    const stored = readStored<PersistedExportSettings>(STORAGE_KEY);
    this.saveAutomatically = stored?.saveAutomatically === true;
    $effect.root(() => {
      $effect(() => {
        writeStored(STORAGE_KEY, {
          saveAutomatically: this.saveAutomatically
        } satisfies PersistedExportSettings);
      });
    });
  }
}

export const exportSettings = new ExportSettingsStore();
