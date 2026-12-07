import { presetProfileId, type PresetFit, type PresetLook } from '#lib/edits/applyPreset.ts';
import { manifestToEdits } from '#lib/edits/manifest.ts';
import type { CameraProfiles } from '#lib/stores/editor/cameraProfiles.svelte.ts';
import type { LensProfiles } from '#lib/stores/editor/lensProfiles.svelte.ts';

export interface PresetFitCtx {
  readonly cameraProfiles: CameraProfiles;
  readonly lensProfiles: LensProfiles;
}

export interface PresetTargetFit extends PresetFit {
  keptCamera: string | null;
}

export async function preparePresetFit(ctx: PresetFitCtx, look: PresetLook): Promise<void> {
  const waits: Promise<unknown>[] = [];
  if (presetProfileId(look)) waits.push(ctx.cameraProfiles.ready());
  if (look.tools.lens) waits.push(ctx.lensProfiles.refit(manifestToEdits(look.manifest).lens));
  await Promise.all(waits);
}

export function presetFit(ctx: PresetFitCtx, look: PresetLook): PresetTargetFit {
  const id = presetProfileId(look);
  const profile = id === null || ctx.cameraProfiles.fits(id);
  const kept = id === null || profile ? null : ctx.cameraProfiles.profile(id);
  return {
    profile,
    keptCamera: profile ? null : (kept?.camera_model ?? 'another camera'),
    lens: (lens) => ctx.lensProfiles.refitNow(lens)
  };
}
