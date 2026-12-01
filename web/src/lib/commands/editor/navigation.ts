import { editorHref } from '#lib/editor/navigation.ts';
import type { KeybindId } from '#lib/shortcuts/table.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { ui, type EditorTab } from '#lib/stores/ui.svelte.ts';
import { goto } from '$app/navigation';
import { page } from '$app/state';
import type { Command } from '#lib/commands/types.ts';
import { editorAssetId, leaveEditor, selectedShapeNudges } from '#lib/commands/editor/context.ts';
import { returnPath } from '#lib/utils/route.ts';
import { mdiArrowLeft } from '@mdi/js';
import { backExit } from '#lib/browse/backToGrid.ts';
import { allows } from '#lib/browse/capabilities.ts';
import type { AssetSummary } from '#lib/types/album.ts';

function openInEditor(id: string): void {
  void goto(editorHref(id, returnPath()), { replace: true });
}

function developableFrom(id: string, delta: number): AssetSummary | null {
  const step = (from: string) => (delta < 0 ? browsing.prevOf(from) : browsing.nextOf(from));
  let target = step(id);
  while (target && !allows(target, 'develop')) target = step(target.id);
  return target;
}

function navigate(id: string, delta: number): void {
  const target = developableFrom(id, delta);
  if (target) {
    browsing.prefetchNear(target.id);
    openInEditor(target.id);
    return;
  }
  const request = delta < 0 ? browsing.requestPrevious() : browsing.requestMore();
  void request.then((loaded) => {
    if (loaded && page.params.id === id) navigate(id, delta);
  });
}

function openTab(tab: EditorTab, bind: KeybindId): Command {
  return { id: `editor.open.${tab}`, contexts: ['editor'], bind, run: () => ui.openTab(tab) };
}

export const editorBack = {
  id: 'editor.backToGrid',
  contexts: ['editor'],
  label: 'Back',
  icon: mdiArrowLeft,
  bind: 'backToGrid',
  run: () => leaveEditor(editorAssetId(), backExit())
} satisfies Command;

export const NAVIGATION_COMMANDS: readonly Command[] = [
  {
    id: 'editor.navigate',
    contexts: ['editor'],
    bind: 'editorNav',
    yields: selectedShapeNudges,
    run: (trigger) => {
      const id = editorAssetId();
      if (id && trigger) navigate(id, trigger.key === 'ArrowLeft' ? -1 : 1);
    }
  },
  editorBack,
  openTab('develop', 'openDevelop'),
  openTab('geometry', 'openGeometry'),
  openTab('retouch', 'openRetouch'),
  openTab('masks', 'openMasks'),
  openTab('export', 'openExport')
];
