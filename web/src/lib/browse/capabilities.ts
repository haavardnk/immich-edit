import { isCopy } from '#lib/browse/assetKey.ts';
import { ownsAsset } from '#lib/browse/ownership.ts';

export type Capability = 'metadata' | 'trash' | 'stack';
export type Cause = 'shared';

export interface CapabilityAsset {
  id: string;
  ownerId?: string;
}

export interface Blocker {
  capability: Capability;
  cause: Cause;
}

interface Gate {
  cause: Cause;
  skipsBlocked: boolean;
  exempt?: (asset: CapabilityAsset) => boolean;
  one: string;
  many: string;
}

const CAPABILITIES: readonly Capability[] = ['metadata', 'trash', 'stack'];

const PRESENT: Record<Cause, (asset: CapabilityAsset) => boolean> = {
  shared: (asset) => !ownsAsset(asset)
};

const GATES: Record<Capability, Gate> = {
  metadata: {
    cause: 'shared',
    skipsBlocked: false,
    one: 'Shared by another Immich user. Only the owner can rate, flag, label or tag it.',
    many: 'Some selected photos are shared by another Immich user. Only the owner can rate, flag, label or tag them.'
  },
  trash: {
    cause: 'shared',
    skipsBlocked: true,
    exempt: (asset) => isCopy(asset.id),
    one: 'Shared by another Immich user. Only the owner can move a photo to the trash.',
    many: 'Shared by another Immich user. Only the owner can move a photo to the trash.'
  },
  stack: {
    cause: 'shared',
    skipsBlocked: true,
    one: 'Shared by another Immich user. Only the owner can stack it.',
    many: 'The selected photos are shared by another Immich user. Only the owner can stack them.'
  }
};

const DESELECT_LABEL: Record<Cause, string> = {
  shared: 'Deselect shared'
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

export function reasonFor(capability: Capability, single = true): string {
  const gate = GATES[capability];
  return single ? gate.one : gate.many;
}

export function deselectLabel(cause: Cause): string {
  return DESELECT_LABEL[cause];
}
