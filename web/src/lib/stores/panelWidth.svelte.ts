import { readStored, writeStored } from '#lib/utils/storage.ts';

export interface PanelBounds {
  min: number;
  max: number;
  start: number;
}

export function clampPanel(width: number, { min, max, start }: PanelBounds): number {
  if (!Number.isFinite(width)) return start;
  return Math.round(Math.min(max, Math.max(min, width)));
}

export class PanelWidth {
  readonly bounds: PanelBounds;
  #key: string;
  width: number = $state(0);

  constructor(key: string, bounds: PanelBounds) {
    this.#key = key;
    this.bounds = bounds;
    this.width = clampPanel(readStored<{ width: number }>(key)?.width ?? bounds.start, bounds);
  }

  resize = (width: number): void => {
    this.width = clampPanel(width, this.bounds);
  };

  persist = (): void => {
    writeStored(this.#key, { width: this.width });
  };
}
