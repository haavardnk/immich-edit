<script lang="ts">
  import { immichPreviewUrl } from '#lib/api/assets.ts';
  import type { LoupeStage } from '#lib/browse/loupeStage.ts';
  import { runCommand } from '#lib/commands/command.ts';
  import { loupeFullscreen } from '#lib/commands/loupe/view.ts';
  import VideoPlayer from '#lib/components/video/VideoPlayer.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { gestures } from '#lib/gestures/gestures.ts';
  import { swipeRecognizer } from '#lib/gestures/swipe.ts';
  import { tapRecognizer } from '#lib/gestures/tap.ts';
  import { twoFingerTapRecognizer } from '#lib/gestures/twoFingerTap.ts';
  import { playerHost } from '#lib/video/playerHost.svelte.ts';
  import { VideoSession } from '#lib/video/videoSession.svelte.ts';
  import { onDestroy, onMount } from 'svelte';

  const CONTROLS = 'media-control-bar, [data-video-scrub], [data-video-notice]';

  let {
    assetId,
    thumbhash = null,
    checksum = null,
    alt,
    duration,
    stage
  }: {
    assetId: string;
    thumbhash?: string | null;
    checksum?: string | null;
    alt: string;
    duration: number | null;
    stage: LoupeStage | null;
  } = $props();

  const touch = $derived(layout.mode === 'touch');
  const session = new VideoSession({
    idleMs: () => (touch ? 3000 : 2000),
    lockable: () => layout.phone
  });
  let resume = false;

  onMount(() => playerHost.attach(session));
  onDestroy(() => session.controls.dispose());

  function settle(stay: boolean): void {
    if (stay && resume) session.togglePlay();
    resume = false;
  }

  function outside(selector: string): (target: EventTarget | null) => boolean {
    return (target) => !(target instanceof Element && target.closest(selector));
  }

  const mouseGestures = gestures({
    pointerTypes: ['mouse', 'pen'],
    touchAction: null,
    accept: outside('[data-video-controls], [data-video-notice]'),
    recognizers: [tapRecognizer({ tap: () => session.togglePlay() })]
  });

  const touchGestures = gestures({
    pointerTypes: ['touch'],
    accept: outside(CONTROLS),
    recognizers: [
      tapRecognizer({ tap: () => session.controls.toggle() }),
      swipeRecognizer({
        enabled: () => stage !== null,
        start: (progress) => {
          resume = !session.paused;
          if (resume) session.togglePlay();
          stage?.begin(progress);
        },
        move: (progress) => stage?.follow(progress),
        end: (result) => settle((stage?.release(result) ?? 'stay') === 'stay'),
        cancel: () => {
          stage?.cancel();
          settle(true);
        }
      }),
      twoFingerTapRecognizer({ tap: () => runCommand(loupeFullscreen) })
    ]
  });
</script>

<div
  role="group"
  aria-label={alt}
  data-testid="loupe-video-pane"
  class="no-callout relative flex min-h-0 min-w-0 flex-1 overflow-hidden bg-black"
  {@attach mouseGestures}
  {@attach touchGestures}
>
  <VideoPlayer
    {assetId}
    poster={immichPreviewUrl({ id: assetId, thumbhash, checksum })}
    {duration}
    {alt}
    {session}
    {touch}
  />
</div>
