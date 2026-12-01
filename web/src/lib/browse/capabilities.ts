import { isCopy } from '#lib/browse/assetKey.ts';
import { ownsAsset } from '#lib/browse/ownership.ts';
import type { AssetType } from '#lib/types/asset.ts';
import { isVideo } from '#lib/video/media.ts';

export type Capability = 'develop' | 'export' | 'metadata' | 'trash' | 'stack';
export type Cause = 'shared' | 'video';
export type Extent = 'one' | 'all' | 'some';

export interface CapabilityAsset {
  id: string;
  ownerId?: string;
  type?: AssetType;
}

export interface Blocker {
  capability: Capability;
  cause: Cause;
}

interface Gate {
  cause: Cause;
  skipsBlocked: boolean;
  exempt?: (asset: CapabilityAsset) => boolean;
  reasons: Record<Extent, string>;
}

const CAPABILITIES: readonly Capability[] = ['develop', 'export', 'metadata', 'trash', 'stack'];
export const CAUSES: readonly Cause[] = ['shared', 'video'];

const PRESENT: Record<Cause, (asset: CapabilityAsset) => boolean> = {
  shared: (asset) => !ownsAsset(asset),
  video: (asset) => isVideo(asset)
};

function reasons(one: string, all: string, some = all): Record<Extent, string> {
  return { one, all, some };
}

const VIDEO_EDIT = 'Videos cannot be edited.';
const VIDEO_EXPORT = 'Videos cannot be exported.';
const SHARED_TAGS =
  'Shared by another Immich user. Only the owner can rate, flag, label or tag it.';
const SHARED_TRASH = 'Shared by another Immich user. Only the owner can move a photo to the trash.';

const GATES: Record<Capability, Gate> = {
  develop: {
    cause: 'video',
    skipsBlocked: false,
    reasons: reasons(
      VIDEO_EDIT,
      VIDEO_EDIT,
      'Some selected items are videos. Only photos can be edited.'
    )
  },
  export: {
    cause: 'video',
    skipsBlocked: false,
    reasons: reasons(
      VIDEO_EXPORT,
      VIDEO_EXPORT,
      'Some selected items are videos. Only photos can be exported.'
    )
  },
  metadata: {
    cause: 'shared',
    skipsBlocked: false,
    reasons: reasons(
      SHARED_TAGS,
      'Some selected photos are shared by another Immich user. Only the owner can rate, flag, label or tag them.'
    )
  },
  trash: {
    cause: 'shared',
    skipsBlocked: true,
    exempt: (asset) => isCopy(asset.id),
    reasons: reasons(SHARED_TRASH, SHARED_TRASH)
  },
  stack: {
    cause: 'shared',
    skipsBlocked: true,
    reasons: reasons(
      'Shared by another Immich user. Only the owner can stack it.',
      'The selected photos are shared by another Immich user. Only the owner can stack them.'
    )
  }
};

const DESELECT_LABEL: Record<Cause, string> = {
  shared: 'Deselect shared',
  video: 'Deselect videos'
};

export function allows(asset: CapabilityAsset, capability: Capability): boolean {
  const gate = GATES[capability];
  return !PRESENT[gate.cause](asset) || (gate.exempt?.(asset) ?? false);
}

export function blockers(asset: CapabilityAsset): Blocker[] {
  return CAPABILITIES.filter((capability) => !allows(asset, capability)).map((capability) => ({
    capability,
    cause: GATES[capability].cause
  }));
}

export function offendersOf<T extends CapabilityAsset>(
  assets: readonly T[],
  capability: Capability
): T[] {
  return assets.filter((asset) => !allows(asset, capability));
}

export function causedBy<T extends CapabilityAsset>(assets: readonly T[], cause: Cause): T[] {
  return assets.filter((asset) => blockers(asset).some((blocker) => blocker.cause === cause));
}

export function blockedFor(
  assets: readonly CapabilityAsset[],
  capability: Capability,
  count: number = assets.length
): boolean {
  const offenders = offendersOf(assets, capability).length;
  if (!GATES[capability].skipsBlocked) return offenders > 0;
  return assets.length === count && offenders === assets.length;
}

export function causeOf(capability: Capability): Cause {
  return GATES[capability].cause;
}

export function extentOf(offenders: number, count: number): Extent {
  if (count <= 1) return 'one';
  return offenders >= count ? 'all' : 'some';
}

export function refusal(assets: readonly CapabilityAsset[], capability: Capability): string | null {
  if (assets.length === 0 || !blockedFor(assets, capability)) return null;
  return reasonFor(capability, extentOf(offendersOf(assets, capability).length, assets.length));
}

export function reasonFor(capability: Capability, extent: Extent = 'one'): string {
  return GATES[capability].reasons[extent];
}

export function deselectLabel(cause: Cause): string {
  return DESELECT_LABEL[cause];
}
