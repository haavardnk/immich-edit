import {
  getPreferences,
  patchPreferences,
  type CropRatio,
  type Preferences
} from '#lib/api/preferences.ts';
import type { ImportOptions, ImportPreset } from '#lib/api/imports.ts';
import type { SectionEntry } from '#lib/editor/sectionOrder.ts';
import type { ShortcutMap } from '#lib/shortcuts/custom.ts';
import {
  DEFAULT_TILE_OVERLAY,
  isDefaultOverlay,
  type TileOverlay
} from '#lib/browse/tileOverlay.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';

export const DEFAULT_PINNED_SETTINGS: readonly string[] = [
  'exposure',
  'contrast',
  'shadows',
  'vibrance',
  'clarity',
  'sharpen_amount'
];
export const MAX_PINNED_SETTINGS = 64;
export const MAX_CROP_RATIOS = 16;

type Field = keyof Preferences;

function longSideFirst(ratio: CropRatio): CropRatio {
  return ratio.num < ratio.den ? { num: ratio.den, den: ratio.num } : ratio;
}

function sameRatio(a: CropRatio, b: CropRatio): boolean {
  return a.num === b.num && a.den === b.den;
}

class PreferencesStore implements Preferences {
  pinnedSettings = $state.raw<readonly string[] | null>(null);
  shortcuts = $state.raw<ShortcutMap>({});
  desktopSections = $state.raw<readonly SectionEntry[] | null>(null);
  touchSubviews = $state.raw<readonly SectionEntry[] | null>(null);
  cropRatios = $state.raw<readonly CropRatio[] | null>(null);
  maskOverlayColor = $state<string | null>(null);
  tileOverlay = $state.raw<TileOverlay | null>(null);
  importOptions = $state.raw<ImportOptions | null>(null);
  importPresets = $state.raw<readonly ImportPreset[] | null>(null);
  pinsKnown = $state(false);
  #chosen = new Set<Field>();
  #saving: Promise<void> = Promise.resolve();

  get pins(): readonly string[] {
    if (!this.pinsKnown) return [];
    return this.pinnedSettings ?? DEFAULT_PINNED_SETTINGS;
  }

  get savedRatios(): readonly CropRatio[] {
    return this.cropRatios ?? [];
  }

  get overlay(): TileOverlay {
    return this.tileOverlay ?? DEFAULT_TILE_OVERLAY;
  }

  async load(): Promise<void> {
    const remote = await getPreferences().catch(() => null);
    this.pinsKnown = true;
    if (!remote) return;
    if (!this.#chosen.has('pinnedSettings')) this.pinnedSettings = remote.pinnedSettings;
    if (!this.#chosen.has('shortcuts')) this.shortcuts = remote.shortcuts;
    if (!this.#chosen.has('desktopSections')) this.desktopSections = remote.desktopSections;
    if (!this.#chosen.has('touchSubviews')) this.touchSubviews = remote.touchSubviews;
    if (!this.#chosen.has('cropRatios')) this.cropRatios = remote.cropRatios;
    if (!this.#chosen.has('maskOverlayColor')) this.maskOverlayColor = remote.maskOverlayColor;
    if (!this.#chosen.has('tileOverlay')) this.tileOverlay = remote.tileOverlay;
    if (!this.#chosen.has('importOptions')) this.importOptions = remote.importOptions;
    if (!this.#chosen.has('importPresets')) this.importPresets = remote.importPresets;
  }

  reset(): void {
    this.#chosen.clear();
    this.pinnedSettings = null;
    this.shortcuts = {};
    this.desktopSections = null;
    this.touchSubviews = null;
    this.cropRatios = null;
    this.maskOverlayColor = null;
    this.tileOverlay = null;
    this.importOptions = null;
    this.importPresets = null;
    this.pinsKnown = false;
  }

  setShortcuts = (next: ShortcutMap): Promise<void> => this.#write('shortcuts', next);

  setDesktopSections = (next: readonly SectionEntry[] | null): Promise<void> =>
    this.#write('desktopSections', next);

  setTouchSubviews = (next: readonly SectionEntry[] | null): Promise<void> =>
    this.#write('touchSubviews', next);

  setMaskOverlayColor = (next: string | null): Promise<void> =>
    this.#write('maskOverlayColor', next);

  setTileOverlay = (next: TileOverlay): Promise<void> =>
    this.#write('tileOverlay', isDefaultOverlay(next) ? null : next);

  setImportOptions = (next: ImportOptions): Promise<void> => this.#write('importOptions', next);

  setImportPresets = async (next: readonly ImportPreset[]): Promise<boolean> => {
    await this.#write('importPresets', next);
    return this.importPresets === next;
  };

  isPinned = (id: string): boolean => this.pins.includes(id);

  togglePin = (id: string): Promise<void> => {
    const pins = this.pins;
    if (pins.includes(id)) return this.#setPins(pins.filter((pin) => pin !== id));
    if (pins.length >= MAX_PINNED_SETTINGS) {
      toasts.push('info', `Quick holds up to ${MAX_PINNED_SETTINGS} settings`);
      return Promise.resolve();
    }
    return this.#setPins([...pins, id]);
  };

  saveCropRatio = (ratio: CropRatio): Promise<void> => {
    const saved = this.savedRatios;
    const next = longSideFirst(ratio);
    if (saved.some((entry) => sameRatio(entry, next))) return Promise.resolve();
    if (saved.length >= MAX_CROP_RATIOS) {
      toasts.push('info', `You can save up to ${MAX_CROP_RATIOS} crop ratios`);
      return Promise.resolve();
    }
    return this.#write('cropRatios', [...saved, next]);
  };

  removeCropRatio = (ratio: CropRatio): Promise<void> => {
    const saved = this.savedRatios;
    const target = longSideFirst(ratio);
    const next = saved.filter((entry) => !sameRatio(entry, target));
    if (next.length === saved.length) return Promise.resolve();
    return this.#write('cropRatios', next);
  };

  #setPins(next: readonly string[]): Promise<void> {
    this.pinsKnown = true;
    return this.#write('pinnedSettings', next);
  }

  #write<K extends Field>(field: K, value: Preferences[K]): Promise<void> {
    const previous = this.#read(field);
    this.#chosen.add(field);
    this.#assign(field, value);
    const patch: Partial<Preferences> = {};
    patch[field] = value;
    return this.#save(patch, () => {
      if (this.#read(field) === value) this.#assign(field, previous);
    });
  }

  #read<K extends Field>(field: K): Preferences[K] {
    return (this as Preferences)[field];
  }

  #assign<K extends Field>(field: K, value: Preferences[K]): void {
    (this as Preferences)[field] = value;
  }

  #save(patch: Partial<Preferences>, rollback: () => void): Promise<void> {
    this.#saving = this.#saving
      .then(() => patchPreferences(patch))
      .then(
        () => undefined,
        (error: unknown) => {
          rollback();
          toasts.fail('Could not save preferences', error);
        }
      );
    return this.#saving;
  }
}

export const preferences = new PreferencesStore();
