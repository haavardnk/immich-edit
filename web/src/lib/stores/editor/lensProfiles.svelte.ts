import {
  getLensProfile,
  getLensProfiles,
  type LensChoice,
  type LensProfileMatch,
  type ProfileLensEdits
} from '#lib/api/lensProfile.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import { NEUTRAL_LENS, type Edits, type LensEdits } from '#lib/types/edits.ts';
import { errorMessage } from '#lib/utils/errors.ts';

export interface LensProfilesCtx {
  assetId: string | null;
  edits: Edits;
  onCommit(action?: string): Promise<void>;
}

const NO_COEFFICIENTS: ProfileLensEdits = {
  k1: 0,
  k2: 0,
  k3: 0,
  vk1: 0,
  vk2: 0,
  vk3: 0,
  ca_red_scale_x10000: 0,
  ca_blue_scale_x10000: 0
};

export class LensProfiles {
  auto = $state<LensProfileMatch | null>(null);
  error = $state<string | null>(null);
  choices = $state<LensChoice[] | null>(null);
  private picks = $state<Record<string, LensProfileMatch>>({});
  private pending = new Map<string, Promise<LensProfileMatch>>();
  private choicesFor: string | null = null;
  private ctx: LensProfilesCtx;

  constructor(ctx: LensProfilesCtx) {
    this.ctx = ctx;
  }

  get active(): LensProfileMatch | null {
    const name = this.ctx.edits.lens.profile_lens;
    return name === null ? this.auto : (this.picks[name] ?? null);
  }

  load(id: string): void {
    this.auto = null;
    this.error = null;
    getLensProfile(id)
      .then((match) => {
        if (this.ctx.assetId === id) this.auto = match;
      })
      .catch((e: unknown) => {
        if (this.ctx.assetId === id) this.error = errorMessage(e);
      });
  }

  retry = (): void => {
    if (this.ctx.assetId) this.load(this.ctx.assetId);
  };

  reset(): void {
    this.auto = null;
    this.error = null;
    this.choices = null;
    this.picks = {};
    this.pending.clear();
    this.choicesFor = null;
  }

  loadChoices(): void {
    const id = this.ctx.assetId;
    if (!id || this.choicesFor === id) return;
    this.choicesFor = id;
    getLensProfiles(id)
      .then((choices) => {
        if (this.ctx.assetId === id) this.choices = choices;
      })
      .catch((e: unknown) => {
        if (this.ctx.assetId !== id) return;
        this.choicesFor = null;
        this.choices = [];
        toasts.push('error', `Lens profiles failed to load: ${errorMessage(e)}`);
      });
  }

  ensurePick(id: string, name: string): Promise<LensProfileMatch> {
    const known = this.picks[name];
    if (known) return Promise.resolve(known);
    const inflight = this.pending.get(name);
    if (inflight) return inflight;
    const request = getLensProfile(id, name).then((match) => {
      if (this.ctx.assetId === id) this.picks = { ...this.picks, [name]: match };
      return match;
    });
    this.pending.set(name, request);
    const settle = (): void => {
      if (this.pending.get(name) === request) this.pending.delete(name);
    };
    request.then(settle, settle);
    return request;
  }

  syncPick(): void {
    const id = this.ctx.assetId;
    const name = this.ctx.edits.lens.profile_lens;
    if (id && name !== null) this.ensurePick(id, name).catch(() => undefined);
  }

  refitNow(lens: LensEdits): LensEdits {
    const name = lens.profile_lens;
    const match = name === null ? this.auto : (this.picks[name] ?? null);
    const next = { ...lens, profile_lens: match?.picked ? name : null };
    applyCoefficients(next, match?.edits ?? NO_COEFFICIENTS);
    return next;
  }

  refit = async (lens: LensEdits): Promise<LensEdits> => {
    const id = this.ctx.assetId;
    const name = lens.profile_lens;
    if (id && name !== null) await this.ensurePick(id, name).catch(() => undefined);
    return this.refitNow(lens);
  };

  loadActiveCoefficients(): void {
    const coefficients = this.active?.edits;
    if (coefficients) applyCoefficients(this.ctx.edits.lens, coefficients);
  }

  pick = async (name: string | null): Promise<void> => {
    const id = this.ctx.assetId;
    if (!id || name === this.ctx.edits.lens.profile_lens) return;
    let match: LensProfileMatch | null = null;
    if (name !== null) {
      try {
        match = await this.ensurePick(id, name);
      } catch (e) {
        if (this.ctx.assetId === id)
          toasts.push('error', `Lens profile failed: ${errorMessage(e)}`);
        return;
      }
      if (this.ctx.assetId !== id) return;
      if (!match.picked) {
        toasts.push('error', `No ${name} profile fits this camera.`);
        return;
      }
    }
    const lens = this.ctx.edits.lens;
    lens.profile_lens = name;
    if (name === null) {
      lens.profile_enabled = null;
      applyCoefficients(lens, NO_COEFFICIENTS);
    } else {
      applyCoefficients(lens, match?.edits ?? NO_COEFFICIENTS);
      enableProfile(lens);
    }
    await this.ctx.onCommit('Lens Profile');
  };
}

function applyCoefficients(lens: LensEdits, coefficients: ProfileLensEdits): void {
  lens.k1 = coefficients.k1;
  lens.k2 = coefficients.k2;
  lens.k3 = coefficients.k3;
  lens.vk1 = coefficients.vk1;
  lens.vk2 = coefficients.vk2;
  lens.vk3 = coefficients.vk3;
  lens.ca_red_scale_x10000 = coefficients.ca_red_scale_x10000;
  lens.ca_blue_scale_x10000 = coefficients.ca_blue_scale_x10000;
}

export function enableProfile(lens: LensEdits): void {
  lens.profile_enabled = true;
  if (lens.distortion_amount === 0) lens.distortion_amount = NEUTRAL_LENS.distortion_amount;
  if (lens.vignette_amount === 0) lens.vignette_amount = NEUTRAL_LENS.vignette_amount;
}
