import { deleteCopy } from '#lib/api/copies.ts';
import { restoreAssets, trashAssets } from '#lib/api/trash.ts';
import { sourceId } from '#lib/browse/assetKey.ts';
import type { MediaNoun } from '#lib/browse/mediaNoun.ts';
import { chunked } from '#lib/utils/chunked.ts';
import { countOf } from '#lib/utils/plural.ts';
import {
  TRASH_CHUNK,
  planTrash,
  trashBlocked,
  trashedMessage,
  type TrashPlan,
  type TrashTarget
} from '#lib/browse/trash.ts';
import { browsing, type Removal } from './browsing.svelte';
import { immichCapabilities } from './immichCapabilities.svelte';
import { libraryChanged } from './libraryChange';
import { toasts } from './toasts.svelte';
import { dropFromView, type DropOptions, type Landings } from './viewRemoval';

function withVersions(masters: readonly string[]): Set<string> {
  const trashed = new Set(masters);
  for (const asset of browsing.assets) {
    if (asset.copyOf !== undefined && trashed.has(asset.copyOf)) trashed.add(asset.id);
  }
  return trashed;
}

async function inChunks(
  ids: string[],
  send: (chunk: string[]) => Promise<unknown>
): Promise<{ done: string[]; error: unknown }> {
  const done: string[] = [];
  for (const chunk of chunked(ids, TRASH_CHUNK)) {
    try {
      await send(chunk);
    } catch (error) {
      return { done, error };
    }
    done.push(...chunk);
  }
  return { done, error: null };
}

async function deleteAll(ids: string[]): Promise<string[]> {
  const deleted: string[] = [];
  for (const id of ids) {
    const ok = await deleteCopy(id).then(
      () => true,
      () => false
    );
    if (ok) deleted.push(id);
  }
  return deleted;
}

class TrashStore {
  plan = $state<TrashPlan | null>(null);
  private running = false;
  private settle: ((ok: boolean) => void) | null = null;

  request = async (
    picked: readonly TrashTarget[],
    options: DropOptions = {}
  ): Promise<Landings | null> => {
    if (this.plan || this.running) return null;
    const plan = planTrash(picked, browsing.assets);
    if (plan.masters.length > 0 && !immichCapabilities.trash) await immichCapabilities.load();
    const blocked = trashBlocked(plan, immichCapabilities.trash);
    if (blocked) {
      toasts.push('warn', blocked);
      return null;
    }
    this.plan = plan;
    const ok = await new Promise<boolean>((resolve) => {
      this.settle = resolve;
    });
    this.plan = null;
    if (!ok) return null;
    this.running = true;
    try {
      return await this.run(plan, options);
    } finally {
      this.running = false;
    }
  };

  confirm = (): void => this.finish(true);

  cancel = (): void => this.finish(false);

  removeTrashed = (ids: string[], message: string, options: DropOptions = {}): Landings => {
    const { removal, landings } = dropFromView(withVersions(ids), options);
    this.offerUndo(ids, removal, message);
    return landings;
  };

  removeCopy = async (id: string): Promise<void> => {
    try {
      await deleteCopy(id);
    } catch (e) {
      toasts.fail('Delete virtual copy', e);
      return;
    }
    dropFromView(new Set([id]));
    toasts.push('success', 'Virtual copy deleted');
  };

  private finish(ok: boolean): void {
    const settle = this.settle;
    this.settle = null;
    settle?.(ok);
  }

  private async run(plan: TrashPlan, options: DropOptions): Promise<Landings | null> {
    const { done: trashed, error } = await inChunks(plan.masters, trashAssets);
    const deleted = await deleteAll(plan.copies);
    const { removal, landings } = dropFromView(
      new Set([...withVersions(trashed), ...deleted]),
      options
    );
    if (error) toasts.fail('Move to trash', error);
    const kept = plan.copies.length - deleted.length;
    if (kept > 0) {
      toasts.push(
        'warn',
        `${countOf(kept, 'virtual copy was', 'virtual copies were')} not deleted`
      );
    }
    if (trashed.length === 0 && deleted.length === 0) return null;
    const message = trashedMessage(trashed.length, deleted.length, plan.noun);
    if (trashed.length > 0) this.offerUndo(trashed, removal, message, plan.noun);
    else toasts.push('success', message);
    return landings;
  }

  private offerUndo(
    ids: string[],
    removal: Removal,
    message: string,
    noun: MediaNoun = 'photo'
  ): void {
    toasts.push('success', message, {
      action: { label: 'Undo', run: () => void this.restore(ids, removal, noun) }
    });
  }

  private async restore(ids: string[], removal: Removal, noun: MediaNoun): Promise<void> {
    const { done, error } = await inChunks(ids, restoreAssets);
    const restored = new Set(done);
    if (done.length > 0) libraryChanged();
    browsing.reinsert(removal, (asset) => restored.has(sourceId(asset.id)));
    if (error) {
      toasts.fail('Restore from trash', error);
      return;
    }
    toasts.push('success', `Restored ${countOf(done.length, noun)} from the Immich trash`);
  }
}

export const trash = new TrashStore();
