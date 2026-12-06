import {
  restoreExportForm,
  type Destination,
  type ExportFormValues
} from '#lib/panels/export/settings.ts';
import { readStored, writeStored } from '#lib/utils/storage.ts';

const STORAGE_KEY = 'immich-edit:exportSettings';

interface PersistedExportSettings {
  form: Partial<Record<keyof ExportFormValues, unknown>>;
  destination: Destination;
  presetId: string | null;
  saveAutomatically: boolean;
}

class ExportSettingsStore {
  form = $state<ExportFormValues>(restoreExportForm(undefined));
  destination = $state<Destination>('download');
  presetId = $state<string | null>(null);
  saveAutomatically = $state(false);

  constructor() {
    const stored = readStored<PersistedExportSettings>(STORAGE_KEY);
    this.form = restoreExportForm(stored?.form);
    if (stored?.destination === 'immich') this.destination = 'immich';
    if (typeof stored?.presetId === 'string') this.presetId = stored.presetId;
    this.saveAutomatically = stored?.saveAutomatically === true;
    $effect.root(() => {
      $effect(() => {
        writeStored(STORAGE_KEY, {
          form: $state.snapshot(this.form),
          destination: this.destination,
          presetId: this.presetId,
          saveAutomatically: this.saveAutomatically
        } satisfies PersistedExportSettings);
      });
    });
  }
}

export const exportSettings = new ExportSettingsStore();
