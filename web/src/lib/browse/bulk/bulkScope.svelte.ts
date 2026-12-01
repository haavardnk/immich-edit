import { sourceId } from '#lib/browse/assetKey.ts';
import { scopeLine } from '#lib/browse/bulk/bulkRules.ts';
import {
  blockedFor,
  causedBy,
  offendersOf,
  CAUSES,
  extentOf,
  reasonFor,
  type Capability,
  type Cause
} from '#lib/browse/capabilities.ts';
import { nounOf } from '#lib/browse/mediaNoun.ts';
import { isRejected } from '#lib/browse/reject.ts';
import { labelOf } from '#lib/stores/labels.ts';
import { selection } from '#lib/stores/selection.svelte.ts';
import { countOf } from '#lib/utils/plural.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import { commonValue, coverage } from '#lib/utils/selectionState.ts';

export type BulkSource = {
  items: () => readonly AssetSummary[];
  selectingAll: () => boolean;
  selectAll: () => Promise<boolean>;
  cancelSelectAll: () => void;
  partial: () => boolean;
  loadingMore: () => boolean;
  total: () => number | undefined;
  preview?: () => ReadonlySet<string> | null;
};

class BulkScope {
  #source = $state.raw<BulkSource | null>(null);

  readonly items = $derived(this.#source?.items() ?? []);
  readonly selectingAll = $derived(this.#source?.selectingAll() ?? false);
  readonly selecting = $derived(
    this.#source !== null && (selection.selecting || this.selectingAll)
  );
  readonly count = $derived(selection.count);
  readonly #preview = $derived(this.#source?.preview?.() ?? null);
  readonly targetCount = $derived(
    this.selectingAll ? this.items.length : (this.#preview?.size ?? this.count)
  );
  readonly picked = $derived(this.items.filter((asset) => selection.has(asset.id)));
  readonly noun = $derived(nounOf(this.picked));
  readonly targetLabel = $derived(countOf(this.targetCount, this.noun));
  readonly single = $derived(
    !this.selectingAll && this.targetCount === 1 ? (this.picked[0] ?? null) : null
  );
  readonly sources = $derived([...new Set([...selection.selected].map(sourceId))]);
  readonly favorite = $derived(coverage(this.picked, this.count, (a) => a.isFavorite));
  readonly rejected = $derived(coverage(this.picked, this.count, (a) => isRejected(a)));
  readonly rating = $derived(commonValue(this.picked, this.count, (a) => a.exifInfo?.rating ?? 0));
  readonly label = $derived(commonValue(this.picked, this.count, (a) => labelOf(a)));
  readonly partial = $derived(this.#source?.partial() ?? false);
  readonly loadingMore = $derived(this.#source?.loadingMore() ?? false);
  readonly canSelectAll = $derived(
    this.partial || this.items.some((asset) => !selection.has(asset.id))
  );
  readonly scope = $derived(scopeLine(this.items.length, this.#source?.total(), this.partial));
  readonly closeLabel = $derived(
    this.selectingAll || this.count > 0 ? 'Clear selection' : 'Exit selection'
  );

  offenders = (capability: Capability): AssetSummary[] => offendersOf(this.picked, capability);

  blocked = (capability: Capability): boolean => blockedFor(this.picked, capability);

  partly = (capability: Capability): boolean => {
    const offenders = this.offenders(capability).length;
    return offenders > 0 && offenders < this.count;
  };

  reason = (capability: Capability): string =>
    reasonFor(capability, extentOf(this.offenders(capability).length, this.count));

  causedBy = (cause: Cause): AssetSummary[] => causedBy(this.picked, cause);

  readonly deselectable = $derived(
    CAUSES.filter((cause) => {
      const caused = causedBy(this.picked, cause).length;
      return caused > 0 && caused < this.count;
    })
  );

  attach = (source: BulkSource): (() => void) => {
    this.#source = source;
    return () => {
      if (this.#source === source) this.#source = null;
    };
  };

  selectAll = (): Promise<boolean> => this.#source?.selectAll() ?? Promise.resolve(false);

  cancelSelectAll = (): void => this.#source?.cancelSelectAll();
}

export const bulkScope = new BulkScope();
