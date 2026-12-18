<script lang="ts">
  import AssetTile from '#lib/components/browse/AssetTile.svelte';
  import type { AssetGridBox } from '#lib/browse/assetGridLayout.ts';
  import { isCopy } from '#lib/browse/assetKey.ts';
  import { browseTarget, setRating } from '#lib/browse/assetMeta.ts';
  import { loadOverlayMembership } from '#lib/browse/overlayMembership.svelte.ts';
  import { peek } from '#lib/browse/peek.svelte.ts';
  import type { TileFacts } from '#lib/browse/tileContent.ts';
  import { photoIsHdr } from '#lib/browse/tileHdr.ts';
  import { membershipNeed } from '#lib/browse/tileOverlay.ts';
  import { keyHeld, latched } from '#lib/input/modifiers.svelte.ts';
  import { assetAlbums } from '#lib/stores/assetAlbums.svelte.ts';
  import { browseView } from '#lib/stores/browseView.svelte.ts';
  import { editedThumbs } from '#lib/stores/editedThumbs.svelte.ts';
  import { places } from '#lib/stores/places.svelte.ts';
  import { preferences } from '#lib/stores/preferences.svelte.ts';
  import { selection } from '#lib/stores/selection.svelte.ts';
  import { tagCache } from '#lib/stores/tagCache.svelte.ts';
  import { trash } from '#lib/stores/trash.svelte.ts';
  import type { AssetSummary } from '#lib/types/album.ts';

  let {
    items,
    tiles,
    pad,
    selectingAll,
    dragPreview = null
  }: {
    items: readonly AssetSummary[];
    tiles: readonly { asset: AssetSummary; box: AssetGridBox }[];
    pad: number;
    selectingAll: boolean;
    dragPreview?: ReadonlySet<string> | null;
  } = $props();

  let extendKey = $state(false);
  let hoveredId = $state<string | null>(null);

  const need = $derived(membershipNeed(browseView.tileInfo, preferences.overlay));
  const hdrMark = $derived(
    browseView.tileInfo !== 'none' && preferences.overlay.icons.includes('hdr')
  );

  loadOverlayMembership(() => ({
    info: browseView.tileInfo,
    overlay: preferences.overlay,
    ids: tiles.map((tile) => tile.asset.id)
  }));

  function factsOf(id: string): TileFacts {
    return {
      edited: editedThumbs.has(id),
      hdr: hdrMark && photoIsHdr(id),
      albums: need.albums ? assetAlbums.albumsOf(id) : null,
      tags: need.tags ? (tagCache.get(id) ?? null) : null,
      places: places.saved
    };
  }

  const extending = $derived(extendKey || latched('extend'));

  const rangePreview = $derived.by(() => {
    if (selectingAll) return null;
    if (dragPreview) return dragPreview;
    if (!extending || !hoveredId) return null;
    return selection.rangeTarget(
      items.map((asset) => asset.id),
      hoveredId
    );
  });

  function trackExtend(e: KeyboardEvent): void {
    extendKey = keyHeld('extend', e);
  }

  function clearRangePreview(): void {
    extendKey = false;
    hoveredId = null;
  }
</script>

<svelte:window onkeydown={trackExtend} onkeyup={trackExtend} onblur={clearRangePreview} />

{#each tiles as item (item.asset.id)}
  <div
    class="absolute"
    style:top="{pad + item.box.top}px"
    style:left="{pad + item.box.left}px"
    style:width="{item.box.width}px"
    style:height="{item.box.height}px"
  >
    <AssetTile
      asset={item.asset}
      info={browseView.tileInfo}
      overlay={preferences.overlay}
      facts={factsOf(item.asset.id)}
      width={item.box.width}
      height={item.box.height}
      selected={selectingAll || selection.has(item.asset.id)}
      rangePreview={rangePreview?.has(item.asset.id) && !selection.has(item.asset.id)}
      selectionActive={selection.selecting || selectingAll}
      selectMode={selection.mode}
      onToggle={() => {
        if (selectingAll) return;
        selection.toggle(item.asset.id);
        if (selection.has(item.asset.id)) browseView.setActive(item.asset.id);
      }}
      onPreview={() => {
        hoveredId = item.asset.id;
        peek.hover(item.asset.id);
      }}
      onPreviewEnd={() => {
        if (hoveredId === item.asset.id) hoveredId = null;
        peek.leave(item.asset.id);
      }}
      onRange={() => {
        if (selectingAll) return;
        selection.range(
          items.map((asset) => asset.id),
          item.asset.id
        );
      }}
      onActivate={() => browseView.setActive(item.asset.id)}
      onLoupe={() => browseView.openLoupe(item.asset.id)}
      onRate={(rating) => void setRating(browseTarget(item.asset.id), rating)}
      onDeleteCopy={isCopy(item.asset.id) ? () => void trash.removeCopy(item.asset.id) : undefined}
    />
  </div>
{/each}
