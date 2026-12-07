import { presetEdits, type PresetLook } from '#lib/edits/applyPreset.ts';
import { LOOK_AMOUNT_FULL } from '#lib/edits/lookAmount.ts';
import { preparePresetFit, presetFit, type PresetFitCtx } from '#lib/stores/editor/presetFit.ts';
import type { Edits } from '#lib/types/edits.ts';
import { sameValue } from '#lib/utils/sameValue.ts';

export interface AppliedPreset {
  id: string;
  name: string;
  amount: number;
  keptCamera: string | null;
}

interface Applied {
  preset: PresetLook;
  amount: number;
  keptCamera: string | null;
  base: Edits;
  edits: Edits;
  step: number;
}

export interface PresetAppliedCtx extends PresetFitCtx {
  readonly assetId: string | null;
  initialised: boolean;
  edits: Edits;
  onLive(): void;
  onCommit(action?: string): Promise<void>;
}

export interface PresetSteps {
  readonly topStep: number | null;
  replaceStep(id: number, edits: Edits): boolean;
}

export interface PresetAmend {
  steps: PresetSteps;
  save(edits: Edits, action: string): Promise<void>;
}

function presetAction(name: string, amount: number): string {
  return amount === LOOK_AMOUNT_FULL ? `Preset: ${name}` : `Preset: ${name} (${amount}%)`;
}

export class PresetApplied {
  private ctx: PresetAppliedCtx;
  private amend: PresetAmend;
  private applied = $state.raw<Applied | null>(null);

  readonly current = $derived.by<AppliedPreset | null>(() => {
    const applied = this.live();
    if (!applied) return null;
    return {
      id: applied.preset.id,
      name: applied.preset.name,
      amount: applied.amount,
      keptCamera: applied.keptCamera
    };
  });

  constructor(ctx: PresetAppliedCtx, amend: PresetAmend) {
    this.ctx = ctx;
    this.amend = amend;
  }

  apply = async (preset: PresetLook, amount: number): Promise<void> => {
    const assetId = this.ctx.assetId;
    if (!this.ctx.initialised) return;
    await preparePresetFit(this.ctx, preset);
    if (!this.ctx.initialised || this.ctx.assetId !== assetId) return;
    const fit = presetFit(this.ctx, preset);
    const base = $state.snapshot(this.ctx.edits) as Edits;
    this.ctx.edits = presetEdits(base, preset, amount, fit);
    this.ctx.onLive();
    const top = this.amend.steps.topStep;
    const saved = this.ctx.onCommit(presetAction(preset.name, amount));
    const step = this.amend.steps.topStep;
    this.applied =
      step === null || step === top
        ? null
        : {
            preset,
            amount,
            keptCamera: fit.keptCamera,
            base,
            edits: $state.snapshot(this.ctx.edits) as Edits,
            step
          };
    return saved;
  };

  adjust = (amount: number): void => {
    const applied = this.live();
    if (!applied) return;
    const base = $state.snapshot(applied.base) as Edits;
    const fit = presetFit(this.ctx, applied.preset);
    this.ctx.edits = presetEdits(base, applied.preset, amount, fit);
    this.applied = { ...applied, amount, edits: $state.snapshot(this.ctx.edits) as Edits };
    this.ctx.onLive();
  };

  commitBlend = (): Promise<void> => {
    const applied = this.live();
    if (!applied) return Promise.resolve();
    const action = presetAction(applied.preset.name, applied.amount);
    if (!this.amend.steps.replaceStep(applied.step, applied.edits))
      return this.ctx.onCommit(action);
    return this.amend.save(applied.edits, action);
  };

  remove = (): Promise<void> => {
    const applied = this.live();
    if (!applied) return Promise.resolve();
    this.ctx.edits = $state.snapshot(applied.base) as Edits;
    this.applied = null;
    this.ctx.onLive();
    return this.ctx.onCommit(`Remove preset: ${applied.preset.name}`);
  };

  drop = (): void => {
    this.applied = null;
  };

  private live(): Applied | null {
    const applied = this.applied;
    return applied && sameValue(this.ctx.edits, applied.edits) ? applied : null;
  }
}
