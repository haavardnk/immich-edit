import type { Destination, ImportOptions, ImportPreset } from '#lib/api/imports.ts';
import { templateError, IMPORT_NAMES } from '#lib/editor/filenameTemplate.ts';
import { sortPresets, type PresetList } from '#lib/namedPresets/presetNames.ts';
import { library } from '#lib/stores/library.svelte.ts';
import { preferences } from '#lib/stores/preferences.svelte.ts';
import { presets } from '#lib/stores/presets.svelte.ts';
import { sameValue } from '#lib/utils/sameValue.ts';
import { v4 as uuidv4 } from 'uuid';

const DEFAULTS: ImportOptions = {
  album_ids: [],
  tag_ids: [],
  preset: null,
  filename_template: null,
  pairs: 'stack',
  creator: null,
  copyright: null,
  destination: null
};

class ImportOptionsStore implements PresetList<ImportPreset> {
  form = $state.raw<ImportOptions>(DEFAULTS);
  #presetId = $state<string | null>(null);
  #wantsLibrary = $state(false);

  readonly toLibrary = $derived(this.#wantsLibrary || Boolean(this.form.destination));
  readonly presets = $derived(sortPresets(preferences.importPresets ?? []));
  readonly current = $derived(this.presets.find(({ id }) => id === this.#presetId) ?? null);
  readonly edited = $derived(this.current !== null && !sameValue(this.current.options, this.form));
  readonly error = $derived(templateError(this.form.filename_template ?? '', IMPORT_NAMES));

  get loaded(): boolean {
    return preferences.pinsKnown;
  }

  set = (patch: Partial<ImportOptions>): void => {
    this.form = { ...this.form, ...patch };
  };

  apply = (preset: ImportPreset): void => {
    this.#presetId = preset.id;
    this.form = { ...DEFAULTS, ...preset.options };
    this.#wantsLibrary = false;
    this.dropMissing();
  };

  deselect = (): void => {
    this.#presetId = null;
    this.form = DEFAULTS;
    this.#wantsLibrary = false;
  };

  useLibrary = (wanted: boolean, destination: Destination | null = null): void => {
    this.#wantsLibrary = wanted;
    this.set({ destination });
  };

  create = async (name: string): Promise<boolean> => {
    const preset = { id: uuidv4(), name: name.trim(), options: this.form };
    const saved = await preferences.setImportPresets([...this.presets, preset]);
    if (saved) this.#presetId = preset.id;
    return saved;
  };

  update = (preset: ImportPreset): Promise<boolean> =>
    this.#replace({ ...preset, options: this.form });

  rename = (preset: ImportPreset, name: string): Promise<boolean> =>
    this.#replace({ ...preset, name: name.trim() });

  remove = (preset: ImportPreset): Promise<boolean> =>
    preferences.setImportPresets(this.presets.filter(({ id }) => id !== preset.id));

  dropMissing = (): void => {
    const { form } = this;
    const kept = (ids: string[], loaded: boolean, known: readonly { id: string }[]): string[] =>
      loaded ? ids.filter((id) => known.some((item) => item.id === id)) : ids;
    const album_ids = kept(form.album_ids, library.isLoaded('albums'), library.albums);
    const tag_ids = kept(form.tag_ids, library.isLoaded('tags'), library.tags);
    const [look] = kept(form.preset ? [form.preset.id] : [], presets.loaded, presets.presets);
    const found = { album_ids, tag_ids, preset: look ? form.preset : null };
    if (!sameValue(form, { ...form, ...found })) this.set(found);
  };

  #replace(preset: ImportPreset): Promise<boolean> {
    return preferences.setImportPresets(
      this.presets.map((other) => (other.id === preset.id ? preset : other))
    );
  }
}

export const importOptions = new ImportOptionsStore();
