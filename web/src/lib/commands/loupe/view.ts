import { loupeShowsVideo } from '#lib/browse/loupeVideo.ts';
import { greyCanvas } from '#lib/commands/app.ts';
import { loupeCommand, VIEWING } from '#lib/commands/loupe/context.ts';
import { loupeHost } from '#lib/commands/loupe/loupeHost.ts';
import type { Command } from '#lib/commands/types.ts';
import { clipWarnView, fullscreenView, infoView } from '#lib/commands/viewSpecs.ts';
import { browseView } from '#lib/stores/browseView.svelte.ts';
import { ui } from '#lib/stores/ui.svelte.ts';
import { panStep } from '#lib/utils/imageViewport.ts';
import { playerHost } from '#lib/video/playerHost.svelte.ts';
import { mdiFilmstrip, mdiMagnifyPlusOutline, mdiSkipNextOutline } from '@mdi/js';

const showsPhoto = (): boolean => !loupeShowsVideo();

export const loupeInfo = loupeCommand({
  id: 'loupe.info',
  contexts: VIEWING,
  ...infoView,
  pressed: () => browseView.loupeInfoOpen,
  run: () => browseView.toggleLoupeInfo()
});

export const loupeClipWarn = loupeCommand({
  id: 'loupe.clipWarn',
  contexts: VIEWING,
  ...clipWarnView,
  shown: showsPhoto,
  pressed: () => ui.clipWarn,
  run: () => ui.toggleClipWarn()
});

export const loupeFullscreen = loupeCommand({
  id: 'loupe.fullscreen',
  contexts: VIEWING,
  ...fullscreenView,
  run: () => {
    const player = playerHost.current;
    if (player && !ui.fullscreen) player.toggleFullscreen();
    else ui.toggleFullscreen();
  }
});

export const loupeGreyCanvas = loupeCommand({
  ...greyCanvas,
  id: 'loupe.greyCanvas',
  contexts: VIEWING,
  shown: showsPhoto
});

export const loupeAutoAdvance = loupeCommand({
  id: 'loupe.autoAdvance',
  contexts: VIEWING,
  label: 'Auto-advance',
  icon: mdiSkipNextOutline,
  pressed: () => browseView.loupeAutoAdvance,
  run: () => browseView.setLoupeAutoAdvance(!browseView.loupeAutoAdvance)
});

export const loupeZoom = loupeCommand({
  id: 'loupe.zoom',
  contexts: VIEWING,
  label: 'Toggle zoom',
  icon: mdiMagnifyPlusOutline,
  bind: 'zoomToggle',
  shown: showsPhoto,
  run: () => loupeHost.get()?.cycleZoom()
});

export const loupeFilmstrip = loupeCommand({
  id: 'loupe.filmstrip',
  contexts: VIEWING,
  label: () => (browseView.loupeFilmstripShown ? 'Collapse filmstrip' : 'Show filmstrip'),
  icon: mdiFilmstrip,
  bind: 'filmstrip',
  pressed: () => browseView.loupeFilmstripShown,
  run: () => browseView.toggleLoupeFilmstrip()
});

export const LOUPE_VIEW_COMMANDS: readonly Command[] = [
  loupeZoom,
  loupeCommand({
    id: 'loupe.pan',
    contexts: VIEWING,
    bind: 'zoomPan',
    run: (trigger) => {
      const step = trigger ? panStep(trigger.key) : null;
      if (step) loupeHost.get()?.panBy(step[0], step[1]);
    }
  }),
  loupeInfo,
  loupeCommand({
    id: 'loupe.tags',
    contexts: ['loupe'],
    bind: 'toggleTags',
    run: () => (browseView.loupeTagsOpen = !browseView.loupeTagsOpen)
  }),
  loupeClipWarn,
  loupeFullscreen,
  loupeGreyCanvas,
  loupeAutoAdvance,
  loupeFilmstrip
];
