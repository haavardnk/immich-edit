import { allows, reasonFor } from '#lib/browse/capabilities.ts';
import { nounOf, type MediaNoun } from '#lib/browse/mediaNoun.ts';
import type { AssetType } from '#lib/types/asset.ts';
import { countOf } from '#lib/utils/plural.ts';
import { isCopy, sourceId } from './assetKey';
import { externalLibraryNote, inExternalLibrary } from './externalLibrary';

export interface TrashTarget {
  id: string;
  ownerId?: string;
  libraryId?: string;
  type?: AssetType;
}

export interface TrashPlan {
  masters: string[];
  copies: string[];
  versions: string[];
  skipped: number;
  external: number;
  noun: MediaNoun;
}

export interface TrashDialogText {
  title: string;
  confirm: string;
  lines: string[];
}

export const TRASH_CHUNK = 1000;

export const TRASH_OFF =
  "The Immich trash is turned off, so Immich would delete photos for good. Turn the trash on in Immich's administration settings first.";

export function planTrash(
  picked: readonly TrashTarget[],
  loaded: readonly { id: string; copyOf?: string }[]
): TrashPlan {
  const masters = new Set<string>();
  const pickedCopies = new Set<string>();
  let skipped = 0;
  let external = 0;
  for (const target of picked) {
    if (isCopy(target.id)) pickedCopies.add(target.id);
    else if (!allows(target, 'trash')) skipped += 1;
    else if (!masters.has(target.id)) {
      masters.add(target.id);
      if (inExternalLibrary(target)) external += 1;
    }
  }
  const copies = [...pickedCopies].filter((id) => !masters.has(sourceId(id)));
  const versions = loaded
    .filter((a) => a.copyOf !== undefined && masters.has(a.copyOf))
    .map((a) => a.id);
  const noun = nounOf(picked.filter((target) => !isCopy(target.id)));
  return { masters: [...masters], copies, versions, skipped, external, noun };
}

export function trashBlocked(plan: TrashPlan, trashOn: boolean): string | null {
  if (plan.masters.length === 0 && plan.copies.length === 0) return reasonFor('trash');
  if (plan.masters.length > 0 && !trashOn) return TRASH_OFF;
  return null;
}

export function trashLabel(copy: boolean): string {
  return copy ? 'Delete virtual copy' : 'Move to Immich trash';
}

export function trashLabelFor(id: string | null): string {
  return trashLabel(id !== null && isCopy(id));
}

export function trashPeriod(trashDays: number | null): string {
  return trashDays === null ? 'when its trash period ends' : `after ${countOf(trashDays, 'day')}`;
}

export function trashDialogText(plan: TrashPlan, trashDays: number | null): TrashDialogText {
  const masters = plan.masters.length;
  const noun = plan.noun;
  const lines: string[] = [];
  if (masters > 0) {
    const them = masters === 1 ? 'it' : 'them';
    lines.push(
      `${countOf(masters, `${noun} moves`, `${noun}s move`)} to the Immich trash. Immich deletes ${them} for good ${trashPeriod(trashDays)}; restore ${them} from the Immich trash until then.`
    );
  }
  const external = externalLibraryNote(plan.external, masters, noun);
  if (external) lines.push(external);
  if (plan.versions.length > 0) {
    lines.push(
      `${countOf(plan.versions.length, 'virtual copy goes', 'virtual copies go')} with ${masters === 1 ? 'it' : 'them'} and ${plan.versions.length === 1 ? 'comes' : 'come'} back on restore.`
    );
  }
  if (plan.copies.length > 0) {
    lines.push(
      `${countOf(plan.copies.length, 'virtual copy is', 'virtual copies are')} deleted from immich-edit. This cannot be undone.`
    );
  }
  if (plan.skipped > 0) {
    lines.push(
      `${countOf(plan.skipped, `${noun} shared`, `${noun}s shared`)} by another Immich user ${plan.skipped === 1 ? 'is' : 'are'} skipped.`
    );
  }
  if (masters > 0) {
    return { title: trashLabel(false), confirm: 'Move to trash', lines };
  }
  return {
    title: plan.copies.length === 1 ? 'Delete virtual copy' : 'Delete virtual copies',
    confirm: 'Delete',
    lines
  };
}

export function trashedMessage(
  trashed: number,
  deleted: number,
  noun: MediaNoun = 'photo'
): string {
  const parts: string[] = [];
  if (trashed > 0) parts.push(`Moved ${countOf(trashed, noun)} to the Immich trash`);
  if (deleted > 0) {
    const copies = countOf(deleted, 'virtual copy', 'virtual copies');
    parts.push(trashed > 0 ? `deleted ${copies}` : `Deleted ${copies}`);
  }
  return parts.join(' and ');
}
