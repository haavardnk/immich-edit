import {
  selectedTools,
  selectionOf,
  withTools,
  type CopySelection,
  type CopyTool
} from '#lib/editor/copyTools.ts';
import type { Edits } from '#lib/types/edits.ts';

export class ToolSelection {
  checked = $state<CopySelection>(selectionOf([]));
  available = $state.raw<readonly CopyTool[]>([]);
  source = $state.raw<Edits | null>(null);
  touched = $state<CopyTool | null>(null);

  constructor(checked: CopySelection, available: readonly CopyTool[]) {
    this.checked = { ...checked };
    this.available = available;
  }

  get count(): number {
    return selectedTools(this.checked).length;
  }

  offer = (
    available: readonly CopyTool[],
    source: Edits | null,
    touched: CopyTool | null
  ): void => {
    this.available = available;
    this.source = source;
    this.touched = touched;
  };

  setTools = (tools: readonly CopyTool[], value: boolean): void => {
    const shown = tools.filter((tool) => this.available.includes(tool));
    this.checked = withTools(this.checked, shown, value);
  };

  setAll = (value: boolean): void => {
    this.setTools(this.available, value);
  };

  pickOnly = (tools: readonly CopyTool[]): void => {
    this.checked = selectionOf(tools.filter((tool) => this.available.includes(tool)));
  };
}
