<script lang="ts">
  import { hint } from '#lib/shortcuts/labels.ts';
  import type { VideoSession } from '#lib/video/videoSession.svelte.ts';
  import { Icon, Tooltip } from '@immich/ui';
  import {
    mdiFullscreen,
    mdiFullscreenExit,
    mdiPause,
    mdiPlay,
    mdiVolumeHigh,
    mdiVolumeLow,
    mdiVolumeMedium,
    mdiVolumeMute
  } from '@mdi/js';

  const ARROWS = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'];
  const BUTTONS = 'media-play-button, media-mute-button, media-fullscreen-button';

  let { session, hidden, touch }: { session: VideoSession; hidden: boolean; touch: boolean } =
    $props();

  const playLabel = $derived(hint(session.paused ? 'Play' : 'Pause', 'videoPlay'));
  const muteLabel = $derived(hint(session.muted ? 'Unmute' : 'Mute', 'videoMute'));
  const fullscreenLabel = $derived(
    hint(session.fullscreen.active ? 'Exit fullscreen' : 'Fullscreen', 'fullscreen')
  );
  const button = 'size-9 shrink-0 rounded-full p-1.5 touch:size-11 touch:p-2.5';

  function keepKeys(e: KeyboardEvent): void {
    const target = e.target instanceof Element ? e.target : null;
    if (ARROWS.includes(e.key) && target?.closest('media-time-range, media-volume-range')) {
      e.stopPropagation();
    }
  }

  function releaseFocus(e: MouseEvent): void {
    if (e.detail === 0 || !(e.target instanceof Element)) return;
    e.target.closest<HTMLElement>(BUTTONS)?.blur();
  }
</script>

<div
  data-video-controls
  noautohide
  role="toolbar"
  aria-label="Video controls"
  tabindex="-1"
  class="pointer-events-auto relative w-full bg-linear-to-t from-black/70 to-transparent px-2 pt-10 pb-[calc(0.25rem+var(--video-foot,0px))] text-white transition-opacity duration-base {hidden
    ? 'pointer-events-none opacity-0'
    : ''}"
  inert={hidden}
  onkeydown={keepKeys}
  onclick={releaseFocus}
>
  <media-control-bar class="flex w-full items-center gap-1">
    <Tooltip text={playLabel}>
      {#snippet child({ props })}
        <media-play-button notooltip class={button} {...props}>
          <Icon slot="play" icon={mdiPlay} size="24" />
          <Icon slot="pause" icon={mdiPause} size="24" />
        </media-play-button>
      {/snippet}
    </Tooltip>
    <media-time-display showduration notooltip class="px-1.5 text-caption tabular-nums"
    ></media-time-display>
    <span class="grow"></span>
    {#if !touch}
      <media-volume-range notooltip class="h-9 w-20"></media-volume-range>
    {/if}
    <Tooltip text={muteLabel}>
      {#snippet child({ props })}
        <media-mute-button notooltip class={button} {...props}>
          <Icon slot="off" icon={mdiVolumeMute} size="24" />
          <Icon slot="low" icon={mdiVolumeLow} size="24" />
          <Icon slot="medium" icon={mdiVolumeMedium} size="24" />
          <Icon slot="high" icon={mdiVolumeHigh} size="24" />
        </media-mute-button>
      {/snippet}
    </Tooltip>
    <Tooltip text={fullscreenLabel}>
      {#snippet child({ props })}
        <media-fullscreen-button notooltip class={button} {...props}>
          <Icon slot="enter" icon={mdiFullscreen} size="24" />
          <Icon slot="exit" icon={mdiFullscreenExit} size="24" />
        </media-fullscreen-button>
      {/snippet}
    </Tooltip>
  </media-control-bar>
  <media-time-range data-video-scrub notooltip class="block h-6 w-full touch:h-11"
  ></media-time-range>
</div>
