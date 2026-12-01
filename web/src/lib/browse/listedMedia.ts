import { nounOf, type MediaNoun } from '#lib/browse/mediaNoun.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { countOf } from '#lib/utils/plural.ts';

export function listedNoun(ids: readonly string[]): MediaNoun {
  const wanted = new Set(ids);
  return nounOf(browsing.assets.filter((asset) => wanted.has(asset.id)));
}

export function listedCount(ids: readonly string[], count = ids.length): string {
  return countOf(count, listedNoun(ids));
}
