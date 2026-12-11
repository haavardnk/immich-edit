import { LOUPE_RELEASE_FALLBACK_MS, releaseLoupe } from '#lib/browse/loupeRelease.ts';
import { restoreBrowse } from '#lib/browse/restore.ts';
import { browseView } from '#lib/stores/browseView.svelte.ts';
import { warmNeighbours } from '#lib/editor/neighbours.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { editor } from '#lib/stores/editor.svelte.ts';
import { returnPath } from '#lib/utils/route.ts';
import { publishToViewer } from '#lib/viewer/publish.svelte.ts';
import { onDestroy, onMount, untrack } from 'svelte';
import { on } from 'svelte/events';
import { toolOpen } from '#lib/stores/editor/toolOpen.ts';

function guardPendingSave(event: BeforeUnloadEvent): void {
  if (!editor.saving) return;
  event.preventDefault();
  event.returnValue = '';
}

export function runEditorRoute(id: () => string): void {
  $effect(() => {
    const current = id();
    void untrack(() => editor.load(current));
  });

  $effect(() => {
    if (!browseView.loupeBehindEditor) return;
    const timer = setTimeout(releaseLoupe, LOUPE_RELEASE_FALLBACK_MS);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    if (editor.previewUrl || editor.previewFrame || editor.error || editor.unsupported)
      untrack(releaseLoupe);
  });

  $effect(() => {
    const current = id();
    untrack(() => {
      if (browseView.loupeBehindEditor && current !== browseView.loupeId) {
        browseView.releaseLoupeBehindEditor();
      }
      if (browseView.editorReturnLoupeId !== null && current !== browseView.editorReturnLoupeId) {
        browseView.setEditorReturnLoupe(current);
      }
    });
  });

  let warmedFor: string | null = null;

  $effect(() => {
    const current = editor.assetId;
    const shown = editor.previewUrl !== null || editor.previewFrame !== null;
    if (!current || !shown || current === warmedFor) return;
    if (warmNeighbours(current)) warmedFor = current;
  });

  $effect(() => {
    if (!toolOpen('masks')) editor.leaveMasks();
    if (!toolOpen('retouch')) editor.activeRetouchId = null;
  });

  let proof = { space: editor.proofSpace, warn: editor.gamutWarn };
  $effect(() => {
    const next = { space: editor.proofSpace, warn: editor.gamutWarn };
    if (next.space === proof.space && next.warn === proof.warn) return;
    proof = next;
    untrack(editor.reproof);
  });

  $effect(() => on(window, 'beforeunload', guardPendingSave));

  publishToViewer();

  onMount(() => {
    if (browsing.assets.length > 0) return;
    void restoreBrowse(returnPath(), id());
  });

  onDestroy(() => {
    void editor.endGeometrySession().finally(() => editor.unload());
  });
}
