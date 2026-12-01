<script lang="ts">
  import { videoPlaybackUrl } from '#lib/api/video.ts';
  import VideoControlBar from '#lib/components/video/VideoControlBar.svelte';
  import VideoNotice from '#lib/components/video/VideoNotice.svelte';
  import { isPointerFocused } from '#lib/utils/pointerFocus.ts';
  import { loadMediaChrome } from '#lib/video/mediaChrome.ts';
  import type { VideoSession } from '#lib/video/videoSession.svelte.ts';
  import { shift } from '#lib/motion/shift.ts';
  import { LoadingSpinner } from '@immich/ui';
  import { onMount, untrack } from 'svelte';

  let {
    assetId,
    poster,
    duration,
    alt,
    session,
    touch
  }: {
    assetId: string;
    poster: string;
    duration: number | null;
    alt: string;
    session: VideoSession;
    touch: boolean;
  } = $props();

  let controller = $state<HTMLElement | null>(null);
  let video = $state<HTMLVideoElement | null>(null);
  let defined = $state(false);
  let unavailable = $state(false);

  const seconds = $derived(duration === null ? undefined : duration / 1000);
  const fade = 'transition-opacity duration-base';

  let mounted = false;
  let hovered = false;

  function loadPlayer(): void {
    unavailable = false;
    void loadMediaChrome().then(
      () => {
        if (mounted) defined = true;
      },
      () => {
        if (mounted) unavailable = true;
      }
    );
  }

  onMount(() => {
    mounted = true;
    loadPlayer();
    return () => {
      mounted = false;
    };
  });

  $effect(() => {
    if (!defined || !controller || !video) return;
    const elements = { controller, video };
    return untrack(() => session.bind(elements));
  });

  function inControls(e: Event): boolean {
    return e.target instanceof Element && e.target.closest('[data-video-controls]') !== null;
  }

  function pointerMoved(e: PointerEvent): void {
    if (e.pointerType !== 'mouse') return;
    hovered = true;
    if (inControls(e)) {
      session.controls.pin('hover');
      return;
    }
    session.controls.unpin('hover', false);
    session.controls.wake();
  }

  function pointerLeft(e: PointerEvent): void {
    if (e.pointerType !== 'mouse' || !hovered) return;
    hovered = false;
    session.controls.unpin('hover', false);
    if (!session.paused) session.controls.sleep();
  }

  function focused(e: FocusEvent): void {
    if (inControls(e) && !isPointerFocused(e.target)) session.controls.pin('focus');
  }

  function blurred(): void {
    session.controls.unpin('focus', !session.paused);
  }

  function retry(): void {
    if (unavailable) loadPlayer();
    else session.retry();
  }
</script>

<div
  role="presentation"
  class="video-player relative flex min-h-0 min-w-0 flex-1 {touch ? 'video-touch' : ''}"
  onpointermove={pointerMoved}
  onpointerleave={pointerLeft}
  onfocusin={focused}
  onfocusout={blurred}
>
  <img
    src={poster}
    {alt}
    draggable="false"
    data-testid="video-poster"
    class="pointer-events-none absolute inset-0 h-full w-full object-contain select-none {fade} {session.ready
      ? 'opacity-0'
      : ''}"
  />
  <media-controller
    bind:this={controller}
    nohotkeys
    autohide="-1"
    gesturesdisabled
    defaultduration={seconds}
    aria-label={alt}
    class="absolute inset-0 flex {fade} {defined ? '' : 'opacity-0'}"
  >
    <!-- svelte-ignore a11y_media_has_caption -->
    <video
      bind:this={video}
      slot="media"
      src={videoPlaybackUrl(assetId)}
      playsinline
      preload="metadata"
      loop
      disablepictureinpicture
      data-testid="video-media"
      class="h-full w-full object-contain {fade} {session.ready ? '' : 'opacity-0'}"
    >
    </video>
    <div
      slot="centered-chrome"
      noautohide
      class="pointer-events-none flex items-center justify-center"
    >
      {#if unavailable}
        <VideoNotice cause="player" onRetry={retry} />
      {:else if session.failed}
        <VideoNotice cause="codec" onRetry={retry} />
      {:else if session.stalled}
        <div class="text-white" role="status" aria-label="Loading video" transition:shift>
          <LoadingSpinner size="giant" />
        </div>
      {/if}
    </div>
    <VideoControlBar {session} {touch} hidden={!session.ready || session.chromeHidden} />
  </media-controller>
</div>

<style>
  .video-player media-controller {
    --media-background-color: transparent;
    --media-control-background: transparent;
    --media-control-hover-background: transparent;
    --media-primary-color: currentColor;
    --media-secondary-color: transparent;
    --media-text-color: currentColor;
    --media-icon-color: currentColor;
    --media-font-family: inherit;
    --media-range-padding: 0;
    --media-range-track-height: 4px;
    --media-range-track-border-radius: 9999px;
    --media-range-bar-color: var(--color-primary);
    --media-range-track-background: color-mix(in oklab, currentColor 30%, transparent);
    --media-time-range-buffered-color: color-mix(in oklab, currentColor 50%, transparent);
    --media-range-thumb-background: var(--color-primary);
    --media-range-thumb-width: 14px;
    --media-range-thumb-height: 14px;
    --media-range-thumb-opacity: 0;
    --media-range-thumb-transition: opacity var(--transition-duration-fast) var(--ease-standard);
  }

  .video-player :global(media-time-range:hover) {
    --media-range-thumb-opacity: 1;
  }

  .video-touch media-controller {
    --media-range-thumb-opacity: 1;
    --media-range-thumb-width: 18px;
    --media-range-thumb-height: 18px;
  }

  .video-player :global(media-time-display) {
    font-variant-numeric: tabular-nums;
  }
</style>
