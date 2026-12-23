import type { NamedPreset, PresetList } from '#lib/namedPresets/presetNames.ts';
import { focusFirst, focusTargetsAround } from '#lib/utils/focusAround.ts';
import { tick } from 'svelte';

export class PresetRowEditing<P extends NamedPreset> {
  renaming = $state(false);

  private readonly store: () => PresetList<P>;
  private readonly preset: () => P;
  private readonly row: () => HTMLElement | null;

  constructor(store: () => PresetList<P>, preset: () => P, row: () => HTMLElement | null) {
    this.store = store;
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
    if (await this.store().rename(this.preset(), name)) await this.end();
  };

  remove = async (): Promise<void> => {
    const row = this.row();
    const around = row ? focusTargetsAround(row) : [];
    if (!(await this.store().remove(this.preset()))) {
      row?.querySelector<HTMLElement>('[data-preset-actions]')?.focus();
      return;
    }
    await tick();
    focusFirst(around);
  };
}
