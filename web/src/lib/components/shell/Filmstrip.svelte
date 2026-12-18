<script lang="ts">
  import { reveal } from '#lib/motion/reveal.ts';
  import { page } from '$app/state';
  import { untrack } from 'svelte';
  import { observeSize } from '#lib/actions/observeSize.ts';
  import { browsing } from '#lib/stores/browsing.svelte.ts';
  import { ui } from '#lib/stores/ui.svelte.ts';
  import { assetPlaceholder, assetThumbUrl } from '#lib/api/assets.ts';
  import { createFilmstripLayout, visibleFilmstripRange } from '#lib/browse/filmstripLayout.ts';
  import { allows } from '#lib/browse/capabilities.ts';
  import { isRejected } from '#lib/browse/reject.ts';
  import { LABEL_NAMES, LABEL_TEXT, labelOf, type LabelColor } from '#lib/stores/labels.ts';
  import { editorHref } from '#lib/editor/navigation.ts';
  import BottomPanelResizeHandle from './BottomPanelResizeHandle.svelte';
  import ContextMenu from '#lib/components/ContextMenu.svelte';
  import ElementTooltip from '#lib/components/ElementTooltip.svelte';
  import RatingBadge from '#lib/components/browse/RatingBadge.svelte';
  import type { Snippet } from 'svelte';
  import { Icon } from '@immich/ui';
  import { mergeProps } from 'bits-ui';
  import { mdiCircle, mdiCloseCircle, mdiHeart, mdiPlay } from '@mdi/js';
  import { held } from '#lib/input/modifiers.svelte.ts';
  import { scrollSideways } from '#lib/input/sidewaysWheel.ts';
  import { isVideo } from '#lib/video/media.ts';
  import { hdrDisplay } from '#lib/device/hdrDisplay.svelte.ts';

  let {
    currentId: currentIdProp = null,
    onSelect,
    size = 64,
    resizable = false,
    showBadges = false,
    highlightIds,
    collapsed = false,
    menu
  }: {
    currentId?: string | null;
    onSelect?: (id: string, additive: boolean) => void;
    size?: number;
    resizable?: boolean;
    showBadges?: boolean;
    highlightIds?: string[];
    collapsed?: boolean;
    menu?: Snippet<[string]>;
  } = $props();

  const GAP = 4;
  const PAD = 8;
  const OVERSCAN = 3;
  const currentId = $derived(onSelect ? currentIdProp : (page.params.id ?? null));
  const thumbnailHeight = $derived(resizable ? ui.filmstripHeight : size);

  const assets = $derived(
    onSelect ? browsing.visible : browsing.visible.filter((asset) => allows(asset, 'develop'))
  );
  const currentIndex = $derived(assets.findIndex((a) => a.id === currentId));
  const layout = $derived(createFilmstripLayout(assets, thumbnailHeight, GAP, PAD));

  let scrollContainer: HTMLDivElement | undefined = $state();
  let containerWidth = $state(0);
  let scrollLeft = $state(0);

  const view = $derived.by(() => {
    const range = visibleFilmstripRange(
      layout.boxes,
      scrollLeft,
      scrollLeft + containerWidth,
      OVERSCAN
    );
    return {
      startIdx: range.startIndex,
      endIdx: range.endIndex,
      offsetX: layout.boxes[range.startIndex]?.left ?? PAD
    };
  });

  const visibleAssets = $derived(assets.slice(view.startIdx, view.endIdx));

  $effect(() => {
    const last = containerWidth > 0 ? assets[view.endIdx - 1] : undefined;
    if (last) untrack(() => browsing.prefetchNear(last.id));
  });

  function measure(): void {
    if (!scrollContainer) return;
    containerWidth = scrollContainer.clientWidth;
    scrollLeft = scrollContainer.scrollLeft;
  }

  let revealed: { id: string; container: HTMLDivElement } | null = null;

  $effect(() => {
    const container = scrollContainer;
    const id = currentId;
    if (!container || !id || currentIndex < 0) return;
    const box = layout.boxes[currentIndex];
    if (!box) return;
    if (revealed?.id === id && revealed.container === container) return;
    revealed = { id, container };
    const viewLeft = container.scrollLeft;
    const viewWidth = container.clientWidth;
    if (box.left >= viewLeft && box.left + box.width <= viewLeft + viewWidth) return;
    const target = box.left + box.width / 2 - viewWidth / 2;
    const max = Math.max(0, layout.width - viewWidth);
    container.scrollTo({ left: Math.min(Math.max(0, target), max), behavior: 'smooth' });
  });
</script>

{#snippet badges(favorite: boolean, rejected: boolean, label: LabelColor | null)}
  {#if favorite || rejected || label}
    <div
      class="pointer-events-none absolute top-1 right-1 flex flex-col items-center gap-0.5 text-white drop-shadow-md"
    >
      {#if favorite}<Icon icon={mdiHeart} size="14px" aria-hidden="true" />{/if}
      {#if rejected}<Icon icon={mdiCloseCircle} size="14px" aria-hidden="true" />{/if}
      {#if label}
        <div role="img" aria-label="{LABEL_NAMES[label]} label" class={LABEL_TEXT[label]}>
          <Icon icon={mdiCircle} size="12px" aria-hidden="true" />
        </div>
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet videoMark()}
  <div
    role="img"
    aria-label="Video"
    class="pointer-events-none absolute right-1 bottom-1 grid size-4 place-items-center rounded-full bg-black/55 text-white"
  >
    <Icon icon={mdiPlay} size="12px" aria-hidden="true" />
  </div>
{/snippet}

{#snippet stars(rating: number)}
  {#if rating > 0}
    <div
      class="pointer-events-none absolute inset-x-0 bottom-0 flex items-end bg-linear-to-t from-black/75 to-transparent px-1 pt-3 pb-1 text-white drop-shadow-md"
    >
      <RatingBadge {rating} class="font-semibold" />
    </div>
  {/if}
{/snippet}

{#if assets.length > 0}
  <div
    class="relative flex-none border-t border-light-950/12 bg-editor-chrome dark:shadow-filmstrip"
  >
    {#if resizable && !collapsed}
      <BottomPanelResizeHandle label="Resize filmstrip" />
    {/if}
    {#if !collapsed}
      <div class="relative" transition:reveal>
        <div
          class="no-callout overflow-x-auto py-1.5 scrollbar-hidden"
          data-testid="filmstrip-scroll"
          bind:this={scrollContainer}
          use:observeSize={measure}
          onscroll={measure}
          onwheel={scrollSideways}
        >
          <div class="relative" style:width="{layout.width}px" style:height="{thumbnailHeight}px">
            <div class="absolute top-0 flex gap-1" style:left="{view.offsetX}px">
              {#each visibleAssets as asset, visibleIndex (asset.id)}
                {@const box = layout.boxes[view.startIdx + visibleIndex] ?? { width: 0 }}
                {@const isCurrent = asset.id === currentId}
                {@const paneNumber = (highlightIds?.indexOf(asset.id) ?? -1) + 1}
                {@const isMember = !isCurrent && paneNumber > 0}
                {@const rating = asset.exifInfo?.rating ?? 0}
                {@const rejected = isRejected(asset)}
                {#if onSelect}
                  <ContextMenu disabled={!menu}>
                    {#snippet trigger(props)}
                      <ElementTooltip text={asset.originalFileName}>
                        {#snippet child({ props: tip })}
                          <button
                            {...mergeProps(tip, props, {
                              onclick: (e: MouseEvent) =>
                                onSelect(asset.id, held('extend', e) || held('toggle', e))
                            })}
                            type="button"
                            aria-pressed={isCurrent || isMember}
                            class="group relative flex-none overflow-hidden rounded-sm border-2 bg-light-100 outline-none transition-[opacity,border-color,box-shadow] focus-visible:ring-2 focus-visible:ring-primary {isCurrent
                              ? 'border-primary ring-2 ring-primary/60'
                              : isMember
                                ? 'border-primary/75 ring-1 ring-primary/40'
                                : 'border-transparent hover:border-light-950/25'}"
                            style:width="{box.width}px"
                            style:height="{thumbnailHeight}px"
                            aria-label={asset.originalFileName}
                          >
                            <img
                              src={assetThumbUrl(asset)}
                              alt=""
                              loading="lazy"
                              class="{hdrDisplay.tileRange} w-full h-full bg-cover bg-center object-cover transition-[opacity,filter] {isCurrent ||
                              isMember
                                ? 'opacity-100'
                                : 'opacity-55 saturate-75 group-hover:opacity-95 group-hover:saturate-100'}"
                              style:background-image={assetPlaceholder(asset)}
                              class:grayscale={rejected}
                            />
                            {#if paneNumber > 0}
                              <span
                                class="pointer-events-none absolute top-1 left-1 min-w-5 rounded border px-1 text-center text-micro leading-4 font-semibold shadow-sm {isCurrent
                                  ? 'border-primary bg-primary text-light-50'
                                  : 'border-primary/70 bg-light-50/90 text-primary'}"
                              >
                                {paneNumber}
                              </span>
                            {/if}
                            {@render badges(
                              showBadges && asset.isFavorite,
                              showBadges && rejected,
                              labelOf(asset)
                            )}
                            {@render stars(showBadges ? rating : 0)}
                            {#if isVideo(asset)}
                              {@render videoMark()}
                            {/if}
                          </button>
                        {/snippet}
                      </ElementTooltip>
                    {/snippet}
                    {@render menu?.(asset.id)}
                  </ContextMenu>
                {:else}
                  <ElementTooltip text={asset.originalFileName}>
                    {#snippet child({ props: tip })}
                      <a
                        {...tip}
                        href={editorHref(asset.id, page.url.searchParams.get('from'))}
                        aria-label={asset.originalFileName}
                        aria-current={isCurrent ? 'page' : undefined}
                        class="group relative flex-none overflow-hidden rounded-sm border bg-light-100 outline-none transition-[opacity,border-color,box-shadow] focus-visible:ring-2 focus-visible:ring-primary {isCurrent
                          ? 'border-primary ring-1 ring-primary/40'
                          : 'border-hairline hover:border-light-950/25'}"
                        style:width="{box.width}px"
                        style:height="{thumbnailHeight}px"
                      >
                        <img
                          src={assetThumbUrl(asset)}
                          alt=""
                          loading="lazy"
                          class="{hdrDisplay.tileRange} w-full h-full bg-cover bg-center object-cover transition-[opacity,filter] {isCurrent
                            ? 'opacity-100'
                            : 'opacity-65 saturate-75 group-hover:opacity-95 group-hover:saturate-100'}"
                          style:background-image={assetPlaceholder(asset)}
                          class:grayscale={rejected}
                        />
                        {@render badges(
                          showBadges && asset.isFavorite,
                          showBadges && rejected,
                          labelOf(asset)
                        )}
                        {@render stars(showBadges ? rating : 0)}
                      </a>
                    {/snippet}
                  </ElementTooltip>
                {/if}
              {/each}
            </div>
          </div>
        </div>
      </div>
    {/if}
  </div>
{/if}
