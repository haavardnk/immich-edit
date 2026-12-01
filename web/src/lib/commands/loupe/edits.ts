import { copyEditsFrom, pasteEditsTo, pasteOnlyTo } from '#lib/browse/copyPaste.ts';
import { loupeFocusedId, loupeRefusal } from '#lib/browse/loupeActions.ts';
import { loupeCommand, withFocused } from '#lib/commands/loupe/context.ts';
import type { Command } from '#lib/commands/types.ts';
import { virtualCopies } from '#lib/stores/virtualCopies.svelte.ts';
import { hasTextSelection } from '#lib/shortcuts/targets.ts';

function editable(): string | null {
  return hasTextSelection() ? null : loupeFocusedId();
}

const developRefusal = (): string | null => loupeRefusal('develop');
const refused = { enabled: () => !developRefusal(), unavailable: developRefusal };

export const LOUPE_EDIT_COMMANDS: readonly Command[] = [
  loupeCommand({
    id: 'loupe.copyEdits',
    contexts: ['loupe'],
    bind: 'copyEdits',
    ...refused,
    yields: () => !editable(),
    run: withFocused((id) => void copyEditsFrom(id))
  }),
  loupeCommand({
    id: 'loupe.pasteEdits',
    contexts: ['loupe'],
    bind: 'pasteEdits',
    ...refused,
    yields: () => !editable(),
    run: withFocused((id) => void pasteEditsTo([id]))
  }),
  loupeCommand({
    id: 'loupe.pasteOnly',
    contexts: ['loupe'],
    bind: 'pasteOnly',
    ...refused,
    yields: () => !editable(),
    run: withFocused((id) => pasteOnlyTo([id]))
  }),
  loupeCommand({
    id: 'loupe.virtualCopy',
    contexts: ['loupe'],
    bind: 'createVirtualCopy',
    ...refused,
    yields: (trigger) => trigger.repeat || !loupeFocusedId(),
    run: withFocused((id) => void virtualCopies.create([id]))
  })
];
