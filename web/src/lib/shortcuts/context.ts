import { ui } from '#lib/stores/ui.svelte.ts';
import { compare } from '#lib/stores/compare.svelte.ts';
import { browseView } from '#lib/stores/browseView.svelte.ts';
import { onEditorRoute, onImportRoute, onMapRoute, onViewerRoute } from '#lib/utils/route.ts';
import { importView } from '#lib/import/view.svelte.ts';
import type { KeybindContext } from './table';
import { CONTEXT_STACKS } from './stacks';

export function activeContexts(): readonly KeybindContext[] {
  if (onViewerRoute()) return CONTEXT_STACKS.viewer;
  if (onEditorRoute()) {
    const tab = ui.editorTab;
    if (tab === 'masks' || tab === 'retouch' || tab === 'geometry') return CONTEXT_STACKS[tab];
    return CONTEXT_STACKS.editor;
  }
  if (onImportRoute()) return CONTEXT_STACKS[importView.previewing ? 'importPreview' : 'import'];
  if (compare.mode !== 'single') return CONTEXT_STACKS[compare.mode];
  if (browseView.loupeId) return CONTEXT_STACKS.loupe;
  if (onMapRoute()) return CONTEXT_STACKS.map;
  return CONTEXT_STACKS.grid;
}
