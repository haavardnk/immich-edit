import type { EarlierExports, EarlierQuery } from './earlierExports.svelte';
import type { PresetSelection } from './presetSelection.svelte';
import type { ExportScope } from './scope';

export interface ReplaceTarget {
  replaceOriginal: boolean;
}

export interface PresetExporter extends ReplaceTarget {
  readonly presets: PresetSelection;
  readonly shareHints: boolean;
  readonly exportingPresets: boolean;
  readonly earlierPresets: EarlierExports;
  readonly presetQuery: EarlierQuery | null;
  readonly scope: ExportScope;
  readonly exportPresets: () => Promise<boolean>;
  readonly opened: () => void;
}
