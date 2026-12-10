import type { PreviewSpace } from '#lib/api/export.ts';

export function displayGamutIsWide(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(color-gamut: p3)').matches;
}

export function previewColorSpace(
  proofSpace: PreviewSpace,
  gamutWarn: boolean,
  wideGamut: boolean
): PreviewSpace {
  if (proofSpace !== 'srgb' || gamutWarn) return proofSpace;
  return wideGamut ? 'displayp3' : 'srgb';
}
