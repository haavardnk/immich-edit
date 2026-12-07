import { applyCopyTools, type CopySelection } from '#lib/editor/copyTools.ts';
import { withLookAmount } from '#lib/edits/lookAmount.ts';
import { manifestToEdits } from '#lib/edits/manifest.ts';
import type { EditManifest, Edits, LensEdits } from '#lib/types/edits.ts';

export interface PresetLook {
  id: string;
  name: string;
  manifest: EditManifest;
  tools: CopySelection;
}

export interface PresetFit {
  profile: boolean;
  lens(lens: LensEdits): LensEdits;
}

export function presetProfileId(look: PresetLook): string | null {
  if (!look.tools.dcp) return null;
  const dcp = manifestToEdits(look.manifest).color.dcp;
  return dcp.mode === 'profile' && dcp.profile_id ? dcp.profile_id : null;
}

export function presetEdits(
  current: Edits,
  look: PresetLook,
  amount: number,
  fit: PresetFit
): Edits {
  const incoming = withLookAmount(manifestToEdits(look.manifest), amount);
  const tools = { ...look.tools, retouch: false, dcp: look.tools.dcp && fit.profile };
  const merged = applyCopyTools(current, incoming, tools);
  if (tools.lens) merged.lens = fit.lens(merged.lens);
  return merged;
}
