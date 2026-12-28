import { goto } from '$app/navigation';
import type { Command } from '#lib/commands/types.ts';
import { stepGrid } from '#lib/browse/gridResize.ts';
import { importModule } from '#lib/import/module.svelte.ts';
import { importView } from '#lib/import/view.svelte.ts';
import { mdiSd } from '@mdi/js';

const choosing = (): boolean => importModule.scan !== null;

export const openImport = {
  id: 'import.open',
  contexts: ['global'],
  label: 'Import photos',
  icon: mdiSd,
  run: () => void goto('/import')
} satisfies Command;

export const IMPORT_COMMANDS: readonly Command[] = [
  openImport,
  {
    id: 'import.close',
    contexts: ['import'],
    bind: 'importClose',
    gate: 'outsideFields',
    run: importView.close
  },
  {
    id: 'import.preview',
    contexts: ['import'],
    bind: 'importPreview',
    gate: 'outsideControls',
    enabled: choosing,
    run: () => importView.open()
  },
  {
    id: 'import.move',
    contexts: ['import'],
    bind: 'importMove',
    gate: 'outsideWidgets',
    enabled: choosing,
    run: (trigger) => {
      if (trigger) importView.grid?.move(trigger.key);
    }
  },
  {
    id: 'import.selectAll',
    contexts: ['import'],
    bind: 'importSelectAll',
    gate: 'outsideFields',
    enabled: choosing,
    run: () => importModule.scan?.selectAll()
  },
  {
    id: 'import.selectNone',
    contexts: ['import'],
    bind: 'importSelectNone',
    gate: 'outsideFields',
    enabled: choosing,
    run: () => importModule.scan?.selection.clear()
  },
  {
    id: 'import.size',
    contexts: ['import'],
    bind: 'gridSize',
    gate: 'outsideFields',
    run: (trigger) => {
      if (trigger) stepGrid(trigger.key === '-' || trigger.key === '_' ? -1 : 1);
    }
  },
  {
    id: 'import.grid',
    contexts: ['importPreview'],
    bind: 'importGrid',
    gate: 'outsideFields',
    run: importView.toGrid
  },
  {
    id: 'import.check',
    contexts: ['importPreview'],
    bind: 'importCheck',
    gate: 'outsideControls',
    run: importView.toggle
  },
  {
    id: 'import.zoom',
    contexts: ['importPreview'],
    bind: 'importZoom',
    gate: 'outsideFields',
    run: () => importView.toggleZoom?.()
  },
  {
    id: 'import.step',
    contexts: ['importPreview'],
    bind: 'importStep',
    gate: 'outsideWidgets',
    run: (trigger) => importView.step(trigger?.key === 'ArrowLeft' ? -1 : 1)
  }
];
