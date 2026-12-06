import type { ExportPreset } from '#lib/api/exportPresets.ts';
import { focusFirst, focusTargetsAround } from '#lib/utils/focusAround.ts';
import { tick } from 'svelte';
import { exportPresets } from '#lib/panels/export/exportPresets.svelte.ts';

export class PresetRowEditing {
  renaming = $state(false);

  private readonly preset: () => ExportPreset;
  private readonly row: () => HTMLElement | null;

  constructor(preset: () => ExportPreset, row: () => HTMLElement | null) {
    this.preset = preset;
    this.row = row;
  }

  start = (): void => {
    this.renaming = true;
  };

  end = async (): Promise<void> => {
    this.renaming = false;
    await tick();
    this.row()?.querySelector<HTMLElement>('button:not([aria-hidden="true"])')?.focus();
  };

  rename = async (name: string): Promise<void> => {
    if (await exportPresets.rename(this.preset(), name)) await this.end();
  };

  remove = async (): Promise<void> => {
    const row = this.row();
    const around = row ? focusTargetsAround(row) : [];
    if (!(await exportPresets.remove(this.preset()))) {
      row?.querySelector<HTMLElement>('[data-preset-actions]')?.focus();
      return;
    }
    await tick();
    focusFirst(around);
  };
}
