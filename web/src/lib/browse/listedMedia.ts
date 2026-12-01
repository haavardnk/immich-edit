import { nounOf, type MediaNoun } from '#lib/browse/mediaNoun.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { countOf } from '#lib/utils/plural.ts';

export interface ListedOptions {
  unlisted?: MediaNoun;
}

export function listedNoun(ids: readonly string[], options: ListedOptions = {}): MediaNoun {
  const wanted = new Set(ids);
  const listed = browsing.assets.filter((asset) => wanted.has(asset.id));
  const found = new Set(listed.map((asset) => asset.id));
  if (options.unlisted && found.size < wanted.size) return options.unlisted;
  return nounOf(listed);
}

export function listedCount(
  ids: readonly string[],
  count = ids.length,
  options: ListedOptions = {}
): string {
  return countOf(count, listedNoun(ids, options));
}
