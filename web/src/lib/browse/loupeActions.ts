import {
  clearFlags,
  setLabel,
  setRating,
  toggleFavorite,
  toggleReject,
  type MetaOutcome,
  type MetaTarget
} from '#lib/browse/assetMeta.ts';
import { refusal, type Capability } from '#lib/browse/capabilities.ts';
import type { CullKind } from '#lib/browse/cullMark.ts';
import { cullState, type CullActions } from '#lib/browse/cullState.ts';
import { leaveLoupeFor, type Leaving } from '#lib/browse/loupeAway.svelte.ts';
import { advanceFocused, dropPane, leaveMulti, stepLoupe } from '#lib/browse/loupeNav.ts';
import { ratingHud } from '#lib/browse/ratingHud.svelte.ts';
import { editorHref } from '#lib/editor/navigation.ts';
import type { PageTurn } from '#lib/navigation/pageTransition.ts';
import { browseView } from '#lib/stores/browseView.svelte.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { compare } from '#lib/stores/compare.svelte.ts';
import type { LabelColor } from '#lib/stores/labels.ts';
import { loupeTags } from '#lib/stores/loupeTags.svelte.ts';
import { navHistory } from '#lib/stores/navHistory.ts';
import { recentTags } from '#lib/stores/recentTags.svelte.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import { trash } from '#lib/stores/trash.svelte.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import type { TagRef } from '#lib/types/asset.ts';
import { currentPath, isEditorPath } from '#lib/utils/route.ts';
import { goto } from '$app/navigation';
import { page } from '$app/state';

export function loupeFocusedId(): string | null {
  return compare.mode === 'single' ? browseView.loupeId : compare.focusedId;
}

export function loupeAsset(): AssetSummary | null {
  const id = loupeFocusedId();
  return id ? (browsing.assets.find((asset) => asset.id === id) ?? null) : null;
}

export function loupeRefusal(
  capability: Capability,
  id: string | null = loupeFocusedId()
): string | null {
  const asset = id ? browsing.find(id) : null;
  return asset ? refusal([asset], capability) : null;
}

export function canDropPane(): boolean {
  return compare.members.length > 1;
}

export function dropFocusedPane(): void {
  if (canDropPane()) dropPane(compare.focusIndex);
}

function advanceFrom(id: string): void {
  if (compare.mode === 'single') {
    if (browseView.loupeId === id) stepLoupe(1);
  } else if (compare.focusedId === id) advanceFocused(1);
}

interface CullMark {
  kind: CullKind;
  advance: boolean;
}

function announce(target: MetaTarget, kind: CullKind, advance: boolean): void {
  const asset = target.read();
  if (!asset || (kind !== 'rating' && !advance)) return;
  const step = advance ? () => advanceFrom(target.id) : null;
  ratingHud.show(target.id, kind, cullState(asset), step);
}

function cull(write: (target: MetaTarget) => Promise<MetaOutcome>, mark?: CullMark): void {
  const id = loupeFocusedId();
  if (!id) return;
  const target = loupeTags.target(id);
  let announced = false;
  void write({
    ...target,
    patch: (fields) => {
      target.patch(fields);
      if (announced || !mark) return;
      announced = true;
      announce(target, mark.kind, mark.advance);
    }
  });
}

function marked(kind: CullKind): CullMark {
  return { kind, advance: browseView.loupeAutoAdvance };
}

export function rateFocused(value: number | null): void {
  cull((target) => setRating(target, value), marked('rating'));
}

export function rateFocusedAndAdvance(value: number | null): void {
  cull((target) => setRating(target, value), { kind: 'rating', advance: true });
}

export function favoriteFocused(): void {
  cull(toggleFavorite, marked('favorite'));
}

export function rejectFocused(): void {
  cull(toggleReject, marked('reject'));
}

export function unflagFocused(): void {
  cull(clearFlags);
}

export function labelFocused(color: LabelColor | null): void {
  cull((target) => setLabel(target, color), marked('label'));
}

export const loupeCullActions: CullActions = {
  rate: rateFocused,
  favorite: favoriteFocused,
  reject: rejectFocused,
  label: labelFocused
};

export interface TagActions {
  add: (tag: TagRef) => Promise<void>;
  remove: (tagId: string) => Promise<void>;
  create: (value: string) => Promise<TagRef | null>;
}

export const loupeTagActions: TagActions = {
  add: (tag) => {
    const id = loupeFocusedId();
    return id ? loupeTags.add(id, tag) : Promise.resolve();
  },
  remove: (tagId) => {
    const id = loupeFocusedId();
    return id ? loupeTags.remove(id, tagId) : Promise.resolve();
  },
  create: (value) => {
    const id = loupeFocusedId();
    return id ? loupeTags.createAndAdd(id, value) : Promise.resolve(null);
  }
};

export function tagFocusedRecent(slot: number): void {
  const id = loupeFocusedId();
  const tag = recentTags.tags[slot];
  if (id && tag) void loupeTags.add(id, tag);
}

export function trashFocused(): void {
  const asset = loupeAsset();
  if (compare.mode !== 'single' || !asset) return;
  void trash.request([asset]);
}

type Place = Pick<URL, 'pathname' | 'search'>;

export function leaveLoupeOnNavigate(
  from: Place | undefined,
  to: Place,
  leaving: Leaving
): PageTurn | null {
  const id = loupeFocusedId();
  if (!id) return null;
  if (isEditorPath(to.pathname)) {
    browseView.setEditorReturnLoupe(id);
    return null;
  }
  if (!from || isEditorPath(from.pathname) || browseView.loupeBehindEditor) return null;
  if (from.pathname !== to.pathname && leaving.type === 'link') {
    return leaveLoupeFor(id, from, to, leaving);
  }
  if (from.pathname !== to.pathname || from.search !== to.search) browseView.closeLoupe();
  return null;
}

export function openInEditor(id: string | null = loupeFocusedId()): void {
  if (!id) return;
  const refused = loupeRefusal('develop', id);
  if (refused) {
    toasts.push('info', refused);
    return;
  }
  browseView.setEditorReturnLoupe(id);
  void goto(editorHref(id, currentPath()));
}

export function openLoupeFrom(on: string, to: string, id: string): void {
  browseView.openLoupe(id);
  browseView.loupeReturn = { on, to };
}

export function dismissLoupe(): void {
  const back = browseView.loupeReturn;
  browseView.loupeReturn = null;
  browseView.closeLoupe();
  if (back && back.on === page.url.pathname) navHistory.back(back.to);
}

export function closeToGrid(): void {
  if (compare.mode !== 'single') leaveMulti();
  dismissLoupe();
}
