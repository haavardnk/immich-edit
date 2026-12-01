import type { TagSummary } from '#lib/api/tags.ts';
import type { DialogText, DialogTextPart } from '#lib/browse/dialogText.ts';
import { splitTagValue, tagPathLabel } from '#lib/browse/tagTree.ts';
import { countOf } from '#lib/utils/plural.ts';

function itemsLine(items: number, subtags: number): string {
  if (items === 0) return 'No items have it.';
  const subject = subtags > 0 ? 'They come' : 'It comes';
  return `${subject} off ${countOf(items, 'item')}. The items stay in your library with their other tags.`;
}

export function deleteTagText(tag: TagSummary, subtags: number): DialogText {
  const branch = subtags > 0 ? ` and its ${countOf(subtags, 'sub-tag')}.` : '.';
  const lines: DialogTextPart[][] = [
    ['Immich deletes the tag ', { strong: tagPathLabel(tag.value) }, branch],
    [itemsLine(tag.assetCount ?? 0, subtags)],
    ['This cannot be undone.']
  ];
  return { title: 'Delete tag', confirm: 'Delete tag', lines };
}

export function tagCaption(tag: TagSummary, subtags: number): string {
  const parent = splitTagValue(tag.value).parent;
  return [
    parent ? tagPathLabel(parent) : null,
    tag.assetCount == null ? null : countOf(tag.assetCount, 'item'),
    subtags > 0 ? countOf(subtags, 'sub-tag') : null
  ]
    .filter((part) => part !== null)
    .join(' · ');
}
