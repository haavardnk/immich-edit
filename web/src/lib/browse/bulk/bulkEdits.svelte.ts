import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
import type { BulkMenuAction, BulkSheetRow } from '#lib/browse/bulk/bulkMenu.ts';
import { fileStem } from '#lib/browse/bulk/bulkRules.ts';
import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
import { copyEditsFrom } from '#lib/browse/copyPaste.ts';
import { clipboard } from '#lib/stores/clipboard.svelte.ts';
import { editedThumbs } from '#lib/stores/editedThumbs.svelte.ts';
import { selection } from '#lib/stores/selection.svelte.ts';
import {
  mdiClipboardCheckOutline,
  mdiContentCopy,
  mdiContentDuplicate,
  mdiContentPaste,
  mdiRestore,
  mdiViewGridPlusOutline
} from '@mdi/js';

class BulkEdits {
  readonly #blocked = $derived(bulkScope.count === 0 || bulkActions.metaBusy);
  readonly #source = $derived(clipboard.source ? `from ${fileStem(clipboard.source)}` : null);
  readonly #copyId = $derived.by(() => {
    const id = bulkScope.single?.id;
    return id !== undefined && editedThumbs.getHash(id) !== undefined ? id : null;
  });
  readonly #edited = $derived([...selection.selected].some((id) => editedThumbs.has(id)));

  readonly applyPreset: BulkSheetRow = $derived({
    label: 'Apply preset…',
    title: 'Apply preset',
    icon: mdiViewGridPlusOutline,
    bind: null,
    detail: null,
    disabled: this.#blocked
  });

  readonly copy: BulkMenuAction | null = $derived.by(() => {
    const id = this.#copyId;
    if (id === null) return null;
    return {
      label: 'Copy edits',
      icon: mdiContentCopy,
      bind: 'copyEdits',
      detail: null,
      disabled: bulkActions.metaBusy,
      run: () => void copyEditsFrom(id)
    };
  });

  readonly paste: BulkMenuAction | null = $derived(
    clipboard.has
      ? {
          label: 'Paste edits',
          icon: mdiContentPaste,
          bind: 'pasteEdits',
          detail: this.#source,
          disabled: this.#blocked,
          run: () => void bulkActions.paste()
        }
      : null
  );

  readonly pasteOnly: BulkMenuAction | null = $derived(
    clipboard.has
      ? {
          label: 'Paste only…',
          icon: mdiClipboardCheckOutline,
          bind: 'pasteOnly',
          detail: null,
          disabled: this.#blocked,
          run: bulkActions.pasteOnly
        }
      : null
  );

  readonly reset: BulkMenuAction | null = $derived(
    this.#edited
      ? {
          label: 'Reset edits',
          icon: mdiRestore,
          bind: null,
          detail: null,
          disabled: this.#blocked,
          run: () => void bulkActions.resetEdits()
        }
      : null
  );

  readonly copies: BulkMenuAction = $derived({
    label: bulkScope.count === 1 ? 'Create virtual copy' : 'Create virtual copies',
    icon: mdiContentDuplicate,
    bind: 'createVirtualCopy',
    detail: null,
    disabled: this.#blocked,
    run: () => void bulkActions.createCopies()
  });
}

export const bulkEdits = new BulkEdits();
