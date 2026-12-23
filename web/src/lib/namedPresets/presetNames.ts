export interface NamedPreset {
  id: string;
  name: string;
}

export interface PresetList<P extends NamedPreset> {
  readonly presets: readonly P[];
  readonly loaded: boolean;
  readonly current: P | null;
  readonly rename: (preset: P, name: string) => Promise<boolean>;
  readonly remove: (preset: P) => Promise<boolean>;
}

function nameKey(name: string): string {
  return name.trim().replace(/[A-Z]/g, (letter) => letter.toLowerCase());
}

export function presetNameTaken(
  presets: readonly NamedPreset[],
  name: string,
  except: string | null = null
): boolean {
  const key = nameKey(name);
  return presets.some((preset) => preset.id !== except && nameKey(preset.name) === key);
}

export function sortPresets<P extends NamedPreset>(presets: readonly P[]): P[] {
  return [...presets].sort((a, b) => (nameKey(a.name) < nameKey(b.name) ? -1 : 1));
}
