import type { Edits } from '#lib/types/edits.ts';
import { clipboard, type ClipboardPayload } from '#lib/stores/clipboard.svelte.ts';
import {
  COPY_TOOLS,
  DEFAULT_COPY_SELECTION,
  selectedTools,
  selectionOf,
  type CopySelection,
  type CopyTool
} from '#lib/editor/copyTools.ts';
import { ToolSelection } from '#lib/editor/toolSelection.svelte.ts';

export type CopyDialogMode = 'copy' | 'paste';

class CopyDialogStore {
  open = $state(false);
  mode = $state<CopyDialogMode>('copy');
  readonly copying = new ToolSelection(DEFAULT_COPY_SELECTION, COPY_TOOLS);
  readonly pasting = new ToolSelection(selectionOf([]), []);
  sourceName = $state<string | null>(null);
  private onCopied: (() => void) | null = null;
  private onPaste: ((tools: CopySelection) => void) | null = null;

  get tools(): ToolSelection {
    return this.mode === 'paste' ? this.pasting : this.copying;
  }

  show = (
    edits: Edits,
    onCopied?: () => void,
    sourceName: string | null = null,
    touched: CopyTool | null = null
  ): void => {
    this.mode = 'copy';
    this.copying.offer(COPY_TOOLS, structuredClone(edits) as Edits, touched);
    this.sourceName = sourceName;
    this.onCopied = onCopied ?? null;
    this.onPaste = null;
    this.open = true;
  };

  showPaste = (
    payload: ClipboardPayload,
    onPaste: (tools: CopySelection) => void,
    sourceName: string | null = null
  ): void => {
    this.mode = 'paste';
    this.pasting.checked = { ...payload.tools };
    this.pasting.offer(selectedTools(payload.tools), payload.edits, payload.touched);
    this.sourceName = sourceName;
    this.onPaste = onPaste;
    this.onCopied = null;
    this.open = true;
  };

  confirm = (): void => {
    const tools = this.tools;
    if (!tools.source || tools.count === 0) return;
    if (this.mode === 'paste') {
      const onPaste = this.onPaste;
      const checked = { ...tools.checked };
      this.close();
      onPaste?.(checked);
      return;
    }
    clipboard.copy(tools.source, tools.checked, this.sourceName, tools.touched);
    const onCopied = this.onCopied;
    this.close();
    onCopied?.();
  };

  cancel = (): void => {
    this.close();
  };

  private close(): void {
    this.open = false;
    this.copying.source = null;
    this.pasting.source = null;
    this.onCopied = null;
    this.onPaste = null;
  }
}

export const copyDialog = new CopyDialogStore();
