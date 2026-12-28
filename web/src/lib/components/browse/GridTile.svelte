<script lang="ts">
  import AssetTile from '#lib/components/browse/AssetTile.svelte';
  import type { AssetGridBox } from '#lib/browse/assetGridLayout.ts';
  import { isCopy } from '#lib/browse/assetKey.ts';
  import { browseTarget, setRating } from '#lib/browse/assetMeta.ts';
  import { peek } from '#lib/browse/peek.svelte.ts';
  import type { RangeHover } from '#lib/browse/rangeHover.svelte.ts';
  import type { TileFacts } from '#lib/browse/tileContent.ts';
  import { browseView } from '#lib/stores/browseView.svelte.ts';
  import { preferences } from '#lib/stores/preferences.svelte.ts';
  import { selection } from '#lib/stores/selection.svelte.ts';
  import { trash } from '#lib/stores/trash.svelte.ts';
  import type { AssetSummary } from '#lib/types/album.ts';

  let {
    asset,
    box,
    facts,
    selectingAll,
    preview,
    hover,
    onRange
  }: {
    asset: AssetSummary;
    box: AssetGridBox;
    facts: TileFacts;
    selectingAll: boolean;
    preview: ReadonlySet<string> | null;
    hover: RangeHover;
    onRange: (id: string) => void;
  } = $props();

  const selected = $derived(selection.has(asset.id));
</script>

<AssetTile
  {asset}
  info={browseView.tileInfo}
  overlay={preferences.overlay}
  {facts}
  width={box.width}
  height={box.height}
  selected={selectingAll || selected}
  rangePreview={preview?.has(asset.id) && !selected}
  selectionActive={selection.selecting || selectingAll}
  selectMode={selection.mode}
  onToggle={() => {
    if (selectingAll) return;
    selection.toggle(asset.id);
    if (selection.has(asset.id)) browseView.setActive(asset.id);
  }}
  onPreview={() => {
    hover.enter(asset.id);
    peek.hover(asset.id);
  }}
  onPreviewEnd={() => {
    hover.leave(asset.id);
    peek.leave(asset.id);
  }}
  onRange={() => {
    if (!selectingAll) onRange(asset.id);
  }}
  onActivate={() => browseView.setActive(asset.id)}
  onLoupe={() => browseView.openLoupe(asset.id)}
  onRate={(rating) => void setRating(browseTarget(asset.id), rating)}
  onDeleteCopy={isCopy(asset.id) ? () => void trash.removeCopy(asset.id) : undefined}
/>
