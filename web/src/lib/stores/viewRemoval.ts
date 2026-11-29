import { sourceId } from '#lib/browse/assetKey.ts';
import { browseView } from '#lib/stores/browseView.svelte.ts';
import { browsing, type Removal } from '#lib/stores/browsing.svelte.ts';
import { libraryChanged } from '#lib/stores/libraryChange.ts';
import { selection } from '#lib/stores/selection.svelte.ts';
import type { AssetSummary } from '#lib/types/album.ts';

export type Landings = ReadonlyMap<string, string | null>;

export interface ViewDrop {
  removal: Removal;
  landings: Landings;
}

export interface DropOptions {
  successors?: ReadonlyMap<string, AssetSummary>;
  follow?: readonly string[];
}

function neighbourOf(id: string, gone: ReadonlySet<string>): string | null {
  let next = browsing.nextOf(id);
  while (next && gone.has(next.id)) next = browsing.nextOf(next.id);
  if (next) return next.id;
  let prev = browsing.prevOf(id);
  while (prev && gone.has(prev.id)) prev = browsing.prevOf(prev.id);
  return prev?.id ?? null;
}

function shownSuccessor(id: string, successors: ReadonlyMap<string, AssetSummary>): string | null {
  const next = successors.get(sourceId(id));
  return next && browsing.visible.some((asset) => asset.id === next.id) ? next.id : null;
}

type Pointers = Pick<typeof browseView, 'loupeId' | 'activeId' | 'editorReturnLoupeId'>;

function movePointers(from: Pointers, landings: Landings): void {
  const land = (id: string | null) => (id === null ? undefined : landings.get(id));
  const loupe = land(from.loupeId);
  if (loupe) browseView.openLoupe(loupe);
  else if (loupe === null) {
    browseView.closeLoupe();
    browseView.setActive(from.activeId === from.loupeId ? null : from.activeId);
  }
  const active = land(from.activeId);
  if (active !== undefined) browseView.setActive(active);
  const editorReturn = land(from.editorReturnLoupeId);
  if (editorReturn !== undefined) browseView.setEditorReturnLoupe(editorReturn);
}

function moveSelection(
  picked: readonly string[],
  ids: ReadonlySet<string>,
  successors: ReadonlyMap<string, AssetSummary>
): void {
  const kept = picked.flatMap((id) => shownSuccessor(id, successors) ?? []);
  selection.forget(ids);
  if (kept.length > 0) selection.setMany(kept, true);
}

export function dropFromView(ids: ReadonlySet<string>, options: DropOptions = {}): ViewDrop {
  const successors = options.successors ?? new Map<string, AssetSummary>();
  const { loupeId, activeId, editorReturnLoupeId } = browseView;
  const pointers = [loupeId, activeId, editorReturnLoupeId, ...(options.follow ?? [])];
  const neighbours = new Map(
    pointers.flatMap((id) => (id !== null && ids.has(id) ? [[id, neighbourOf(id, ids)]] : []))
  );
  const picked = [...selection.selected].filter((id) => ids.has(id));
  libraryChanged();
  const removal = browsing.removeMany(ids, successors);
  const landings = new Map(
    [...neighbours].map(([id, neighbour]) => [id, shownSuccessor(id, successors) ?? neighbour])
  );
  movePointers({ loupeId, activeId, editorReturnLoupeId }, landings);
  moveSelection(picked, ids, successors);
  return { removal, landings };
}
