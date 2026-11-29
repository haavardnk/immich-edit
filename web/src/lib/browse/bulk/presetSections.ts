import type { Preset } from '#lib/api/presets.ts';
import { textMatches } from '#lib/utils/textMatch.ts';

export interface PresetSection {
  key: string;
  title: string;
  items: Preset[];
}

const FAVOURITES = 'Favourites';

export function presetSections(list: readonly Preset[], query: string): PresetSection[] {
  const named = list.some((preset) => preset.group_name);
  const shown = list.filter((preset) => textMatches(preset.name, query));
  const favourites = shown.filter((preset) => preset.favorite);
  const groups = new Map<string, Preset[]>();
  for (const preset of shown) {
    if (preset.favorite) continue;
    const key = preset.group_name ?? '';
    groups.set(key, [...(groups.get(key) ?? []), preset]);
  }
  const keys = [...groups.keys()].sort(
    (a, b) => Number(a === '') - Number(b === '') || a.localeCompare(b)
  );
  const sections = keys.map((key) => ({
    key: `group:${key}`,
    title: key || (named ? 'Ungrouped' : 'All presets'),
    items: groups.get(key) ?? []
  }));
  return favourites.length > 0
    ? [{ key: 'favourites', title: FAVOURITES, items: favourites }, ...sections]
    : sections;
}
