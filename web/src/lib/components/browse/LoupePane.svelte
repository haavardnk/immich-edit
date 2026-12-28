<script lang="ts">
  import {
    paneNatural,
    paneSources,
    type LoadedRender,
    type LoadedSize
  } from '#lib/browse/previewSource.ts';
  import { editedThumbs } from '#lib/stores/editedThumbs.svelte.ts';
  import { frameHdr } from '#lib/browse/frameHdr.svelte.ts';
  import { ui } from '#lib/stores/ui.svelte.ts';
  import {
    FIT_VIEW,
    zoomRatio,
    type View,
    type ViewportMetrics
  } from '#lib/utils/imageViewport.ts';
  import { untrack } from 'svelte';
  import { held } from '#lib/input/modifiers.svelte.ts';
  import { PaneViewport } from '#lib/browse/paneViewport.svelte.ts';
  import PreviewStatusChip from '#lib/components/browse/PreviewStatusChip.svelte';
  import { loupeGestures } from '#lib/browse/loupeGestures.ts';
  import { runCommand } from '#lib/commands/command.ts';
  import { loupeFullscreen } from '#lib/commands/loupe/view.ts';
  import type { LoupeStage } from '#lib/browse/loupeStage.ts';
  import LoupePaneBadges from '#lib/components/browse/LoupePaneBadges.svelte';

  const MAX_SIZE = 2560;
  const SIZES = [768, 1024, 1536, 2048, MAX_SIZE];

  let {
    assetId,
    thumbhash = null,
    checksum = null,
    alt,
    view,
    focused = false,
    showFocus = false,
    badge,
    caption,
    rejected = false,
    onView,
    onFocus,
    onSize,
    sourceLong,
    onMetrics,
    onImage,
    stage = null
  }: {
    assetId: string;
    thumbhash?: string | null;
    checksum?: string | null;
    alt: string;
    view: View;
    focused?: boolean;
    showFocus?: boolean;
    badge?: string;
    caption?: string;
    rejected?: boolean;
    onView: (view: View, solo?: boolean) => void;
    onFocus?: () => void;
    onSize?: (maxEdge: number) => void;
    sourceLong?: number | null;
    onMetrics?: (metrics: ViewportMetrics) => void;
    onImage?: (element: HTMLImageElement) => void;
    stage?: LoupeStage | null;
  } = $props();

  let image = $state<HTMLImageElement | null>(null);
  let preview = $state<HTMLImageElement | null>(null);
  let rendered = $state<LoadedRender | null>(null);
  let previewed = $state<LoadedSize | null>(null);
  let failedSrc = $state<string | null>(null);
  let wasFocused = false;

  const natural = $derived(paneNatural(assetId, rendered, previewed));
  const pane = new PaneViewport({
    natural: () => natural,
    sourceLong: () => sourceLong ?? 0,
    view: () => view
  });
  const maxEdge = $derived(
    quantize(pane.box.w * pane.dpr * Math.max(1, zoomRatio(pane.metrics, view.zoom)))
  );
  const sources = $derived(
    paneSources({ id: assetId, thumbhash, checksum }, rendered, failedSrc, maxEdge, ui.clipWarn)
  );
  const loading = $derived(rendered?.id !== assetId);
  const shownSrc = $derived(loading ? null : (rendered?.src ?? null));
  const rendering = $derived(loading && sources.render !== null);
  const dim = $derived(rejected ? 'opacity-40 grayscale' : '');

  function quantize(value: number): number {
    return SIZES.find((size) => size >= value) ?? MAX_SIZE;
  }

  function sizeOf(id: string, element: HTMLImageElement): LoadedSize {
    return { id, w: element.naturalWidth, h: element.naturalHeight };
  }

  function onRender(id: string, src: string): void {
    if (!image) return;
    rendered = { ...sizeOf(id, image), src };
    frameHdr.learn(id, src);
    onImage?.(image);
  }

  $effect(() => {
    const id = assetId;
    frameHdr.show(id, shownSrc);
    return () => frameHdr.show(id, null);
  });

  function onPreview(id: string): void {
    if (preview) previewed = sizeOf(id, preview);
  }

  const gestures = pane.gestures({
    apply: (next, e) => onView(next, e !== undefined && held('solo', e)),
    press(e) {
      e.preventDefault();
      wasFocused = focused || !showFocus;
      onFocus?.();
    },
    tap(e) {
      if (!wasFocused) return;
      if (pane.zoomed) onView(FIT_VIEW, held('solo', e));
      else gestures.zoomAt(e, ui.zoomLevel, e);
    },
    pointerTypes: ['mouse', 'pen']
  });

  const touchGestures = loupeGestures({
    ...pane.target,
    apply: (next) => onView(next),
    focus: () => onFocus?.(),
    zoomLevel: () => ui.zoomLevel,
    stage: () => stage,
    twoFingerTap: () => runCommand(loupeFullscreen)
  });

  $effect(() => {
    onSize?.(maxEdge);
  });

  $effect(() => {
    const current = pane.metrics;
    untrack(() => onMetrics?.(current));
  });
</script>

<div
  {@attach pane.attach}
  role="button"
  tabindex="0"
  aria-label={pane.label}
  aria-busy={loading}
  class="no-callout relative flex min-h-0 min-w-0 flex-1 items-center justify-center overflow-hidden rounded-sm bg-image-canvas outline-none transition-shadow {pane.cursor} {showFocus
    ? focused
      ? 'border-2 border-primary'
      : 'border-2 border-white/20 hover:border-white/35 focus-visible:border-primary'
    : 'focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-primary'}"
  {...gestures.handlers}
  {@attach touchGestures}
>
  <LoupePaneBadges
    {badge}
    {caption}
    {rejected}
    {focused}
    hdr={badge !== undefined && frameHdr.showsHdr(assetId)}
  />
  {#if pane.box.w > 0}
    {#key assetId}
      {#if sources.underlay}
        <img
          bind:this={preview}
          src={sources.underlay}
          alt=""
          draggable="false"
          data-testid="loupe-immich-preview"
          class="pointer-events-none absolute inset-0 h-full w-full object-contain select-none {dim}"
          style={pane.transform}
          onload={() => onPreview(assetId)}
        />
      {/if}
      {#if sources.render}
        {@const src = sources.render}
        <img
          bind:this={image}
          {src}
          {alt}
          draggable="false"
          class="relative max-w-full max-h-full object-contain select-none {dim}"
          style={pane.transform}
          onload={() => onRender(assetId, src)}
          onerror={() => (failedSrc = src)}
        />
      {/if}
    {/key}
  {/if}
  <PreviewStatusChip
    pending={rendering}
    edited={editedThumbs.has(assetId)}
    hdr={frameHdr.rendersHdr(assetId)}
    episode={assetId}
  />
</div>
