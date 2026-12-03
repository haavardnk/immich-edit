import type { CropRatio } from '#lib/api/preferences.ts';
import { editor } from '#lib/stores/editor.svelte.ts';
import { MAX_RATIO_SIDE, orientedAspect, parseRatioSide } from '#lib/panels/geometry/aspects.ts';
import { applyRatio, draftPortrait, draftRatio } from '#lib/panels/geometry/ratioActions.ts';
import { untrack } from 'svelte';

export type RatioSide = 'width' | 'height';

export const RATIO_SIDE_HINT = `1 … ${MAX_RATIO_SIDE}`;

const MAX_DIGITS = String(MAX_RATIO_SIDE).length;

export class RatioEntryStore {
  asset = $state<string | null>(null);
  sides = $state<Record<RatioSide, string>>({ width: '', height: '' });
  side = $state<RatioSide>('width');

  constructor() {
    $effect.root(() => {
      $effect(() => {
        const current = editor.assetId;
        untrack(() => {
          if (this.asset !== current) this.asset = null;
        });
      });
    });
  }

  get open(): boolean {
    return this.asset !== null && this.asset === editor.assetId;
  }

  get typed(): CropRatio | null {
    const num = parseRatioSide(this.sides.width);
    const den = parseRatioSide(this.sides.height);
    return num !== null && den !== null ? { num, den } : null;
  }

  start = (): void => {
    if (!editor.geometrySession) return;
    const ratio = draftRatio();
    this.sides = {
      width: ratio ? String(ratio.num) : '',
      height: ratio ? String(ratio.den) : ''
    };
    this.side = 'width';
    this.asset = editor.assetId;
  };

  press = (digit: string): void => {
    const current = this.sides[this.side];
    if (current.length >= MAX_DIGITS) return;
    this.sides[this.side] = current === '0' ? digit : current + digit;
  };

  erase = (): void => {
    this.sides[this.side] = this.sides[this.side].slice(0, -1);
  };

  type = (side: RatioSide, raw: string): void => {
    this.sides[side] = raw.replace(/\D/g, '').slice(0, MAX_DIGITS);
  };

  swap = (): void => {
    this.sides = { width: this.sides.height, height: this.sides.width };
  };

  clear = (): void => {
    this.sides = { width: '', height: '' };
    this.side = 'width';
  };

  apply = (): void => {
    const typed = this.typed;
    if (typed) applyRatio(typed);
  };

  pick = (ratio: CropRatio): void => {
    const aspect = orientedAspect(ratio, draftPortrait());
    if (aspect.kind !== 'ratio') return;
    this.sides = { width: String(aspect.num), height: String(aspect.den) };
    applyRatio(aspect);
  };

  close = (apply: boolean): void => {
    if (!this.open) return;
    if (apply) this.apply();
    this.asset = null;
  };
}

export const ratioEntry = new RatioEntryStore();
