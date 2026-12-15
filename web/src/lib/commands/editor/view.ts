import { toggleEditorFullscreen } from '#lib/editor/fullscreen.ts';
import { selectedShapeNudges } from '#lib/commands/editor/context.ts';
import type { Command } from '#lib/commands/types.ts';
import { clipWarnView, fullscreenView, infoView } from '#lib/commands/viewSpecs.ts';
import { layout } from '#lib/device/layout.svelte.ts';
import { editor } from '#lib/stores/editor.svelte.ts';
import { scopes } from '#lib/stores/scopes.svelte.ts';
import { ui } from '#lib/stores/ui.svelte.ts';
import { panStep } from '#lib/utils/imageViewport.ts';
import { openViewer } from '#lib/viewer/openViewer.ts';
import {
  mdiChartHistogram,
  mdiCompare,
  mdiEyeOutline,
  mdiOpenInNew,
  mdiWhiteBalanceSunny
} from '@mdi/js';

function showOriginal(): void {
  if (editor.showingOriginal) return;
  editor.showingOriginal = true;
  editor.onLive();
}

function hideOriginal(): void {
  if (!editor.showingOriginal) return;
  editor.showingOriginal = false;
  editor.onLive();
}

export const editorInfo = {
  id: 'editor.info',
  contexts: ['editor'],
  ...infoView,
  pressed: () => ui.editorInfoOpen,
  enabled: () => !!editor.asset,
  run: ui.toggleEditorInfo
} satisfies Command;

export const editorClipWarn = {
  id: 'editor.clipWarn',
  contexts: ['editor'],
  ...clipWarnView,
  pressed: () => ui.clipWarn,
  run: () => editor.toggleClipWarn()
} satisfies Command;

export const editorHdrRange = {
  id: 'editor.hdrRange',
  contexts: ['editor'],
  label: 'HDR range overlay',
  icon: mdiWhiteBalanceSunny,
  bind: 'hdrRange',
  shown: () => editor.edits.hdr.enabled,
  pressed: () => ui.hdrRange,
  run: () => editor.toggleHdrRange()
} satisfies Command;

export const beforeAfter = {
  id: 'editor.beforeAfter',
  contexts: ['editor'],
  label: 'Compare',
  icon: mdiCompare,
  bind: 'beforeAfter',
  pressed: () => editor.compare.mode !== 'off',
  enabled: () => !editor.geometrySession,
  run: () => editor.compare.cycle()
} satisfies Command;

export const holdOriginal = {
  id: 'editor.holdOriginal',
  contexts: ['editor'],
  label: 'Hold for original',
  icon: mdiEyeOutline,
  bind: 'holdOriginal',
  pressed: () => editor.showingOriginal,
  run: showOriginal,
  release: hideOriginal
} satisfies Command;

export const floatScope = {
  id: 'editor.floatScope',
  contexts: ['editor'],
  label: () => (layout.mode === 'touch' ? 'Histogram' : 'Scope overlay'),
  icon: mdiChartHistogram,
  bind: 'floatScope',
  shown: () => layout.mode !== 'touch' || layout.phone,
  pressed: () => scopes.floating,
  run: () => {
    scopes.toggleFloating();
    if (scopes.needsRender) editor.refreshScopes();
  }
} satisfies Command;

export const editorFullscreen = {
  id: 'editor.fullscreen',
  contexts: ['editor'],
  ...fullscreenView,
  run: toggleEditorFullscreen
} satisfies Command;

export const viewerWindow = {
  id: 'editor.viewerWindow',
  contexts: ['editor'],
  label: 'Open viewer window',
  icon: mdiOpenInNew,
  shown: () => layout.mode !== 'touch',
  run: openViewer
} satisfies Command;

export const VIEW_COMMANDS: readonly Command[] = [
  {
    id: 'editor.pan',
    contexts: ['editor'],
    bind: 'zoomPan',
    yields: selectedShapeNudges,
    run: (trigger) => {
      const step = trigger ? panStep(trigger.key) : null;
      if (step) editor.panBy(step);
    }
  },
  { id: 'editor.zoom', contexts: ['editor'], bind: 'zoomToggle', run: () => editor.cycleZoom() },
  editorInfo,
  {
    id: 'editor.tags',
    contexts: ['editor'],
    bind: 'toggleTags',
    run: () => ui.togglePopover('tags')
  },
  editorClipWarn,
  editorHdrRange,
  beforeAfter,
  holdOriginal,
  floatScope,
  {
    id: 'editor.panels',
    contexts: ['editor'],
    bind: 'togglePanels',
    run: () => ui.togglePanels()
  },
  {
    id: 'editor.chrome',
    contexts: ['editor'],
    bind: 'toggleChrome',
    run: () => ui.toggleChrome()
  },
  editorFullscreen,
  viewerWindow,
  {
    id: 'editor.filmstrip',
    contexts: ['editor'],
    bind: 'filmstrip',
    run: () => ui.toggleEditorFilmstrip()
  },
  {
    id: 'editor.presetStrip',
    contexts: ['editor'],
    bind: 'presetStrip',
    run: () => ui.togglePresetStrip()
  }
];
